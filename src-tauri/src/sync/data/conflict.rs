//! 业务语义比对、受限冲突明细与完整冲突基线。
//! @since Beta v0.14.2

use super::TableKind;
use super::decode::parse_nested;
use super::normalize::{missing_wish_name, normalize_export_record, wish_missing_text};
use super::schema::SchemaProjection;
use super::value::{date, digits, no_skipped_floor, parse_wall_clock};
use super::{
  Column, DATABASE, Kind, MAX_CONFLICT_NAME_BYTES, SyncConflictChange, SyncConflictDetail,
  SyncConflictValue, SyncConflictValues, Table,
};
use chrono::Timelike;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

/// 按客户端 JSON 数字和对象语义比较；数组顺序仍表示业务数据。
/// @since Beta v0.14.2
fn same_json(left: &Value, right: &Value) -> bool {
  match (left, right) {
    (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
    (Value::Array(a), Value::Array(b)) => {
      a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json(a, b))
    }
    (Value::Object(a), Value::Object(b)) => {
      a.len() == b.len() && a.iter().all(|(key, a)| b.get(key).is_some_and(|b| same_json(a, b)))
    }
    _ => left == right,
  }
}

/// 比较投影中的字段；忽略不传输的外链和已知不改变业务值的储存差异。
/// @since Beta v0.14.2
fn same_projected_field(
  table: &Table,
  column: &Column,
  a: &Value,
  b: &Value,
  incoming_json: &mut BTreeMap<&'static str, Option<Value>>,
) -> bool {
  a == b
    || (table.kind == TableKind::GachaRecords
      && column.name == "name"
      && missing_wish_name(a)
      && missing_wish_name(b))
    || (table.kind == TableKind::SpiralAbyss
      && column.name == "skippedFloor"
      && no_skipped_floor(a)
      && no_skipped_floor(b))
    || (column.kind == Kind::Json && {
      let Some(mut local) = parse_nested(a) else { return false };
      // incoming 来自已通过完整 validate_snapshot 的内部 Records；这里只需普通解析，
      // 不再为同一快照 JSON 重扣独立的嵌套预算。local 仍走原有有界解析。
      let Some(incoming) = incoming_json
        .entry(column.name)
        .or_insert_with(|| b.as_str().and_then(|text| serde_json::from_str::<Value>(text).ok()))
      else {
        return false;
      };
      if table.kind == TableKind::RoleCombat && column.name == "detail" {
        // 阵容外链不在同步范围内，本机已有外链不构成业务冲突；不修改缓存原树。
        let mut incoming = (*incoming).clone();
        for value in [&mut local, &mut incoming] {
          if let Some(detail) = value.as_object_mut() {
            detail.remove("lineup_link");
          }
        }
        same_json(&local, &incoming)
      } else {
        same_json(&local, incoming)
      }
    })
}

/// 检查期次两端是否都发生同一合理幅度的本地时钟平移。不推断来源时区或绝对时间。
/// @since Beta v0.14.2
fn compatible_challenge_period_shift(
  local: &Map<String, Value>,
  remote: &Map<String, Value>,
) -> bool {
  if local["startTime"] == remote["startTime"] || local["endTime"] == remote["endTime"] {
    return false;
  }
  let read = |row: &Map<String, Value>| {
    Some((parse_wall_clock(&row["startTime"])?, parse_wall_clock(&row["endTime"])?))
  };
  let Some(((start, end), (other_start, other_end))) = read(local).zip(read(remote)) else {
    return false;
  };
  if start >= end
    || other_start >= other_end
    || [start, end, other_start, other_end].iter().any(|time| time.nanosecond() != 0)
  {
    return false;
  }
  let start_shift = other_start - start;
  let seconds = start_shift.num_seconds();
  // 仅消除整刻钟的等量偏移，边界覆盖 UTC−12 和 UTC+14 之间的差异。
  seconds != 0
    && seconds % (15 * 60) == 0
    && seconds.abs() <= 26 * 60 * 60
    && start_shift == other_end - end
}

/// 两行都来自已校验的快照，不再执行本机数据库旧值迁移。
/// @since Beta v0.14.2
pub(super) fn same_snapshot_row(
  table: &Table,
  left: &Map<String, Value>,
  right: &Map<String, Value>,
) -> bool {
  let shifted =
    table.kind == TableKind::HardChallenge && compatible_challenge_period_shift(left, right);
  let mut cache = BTreeMap::new();
  table.columns.iter().all(|column| {
    column.name == "updated"
      || (shifted && matches!(column.name, "startTime" | "endTime"))
      || same_projected_field(table, column, &left[column.name], &right[column.name], &mut cache)
  })
}

/// 同一比较结果用于判定和解释冲突；只有无业务差异的危战才忽略期次时钟平移。
/// @since Beta v0.14.2
pub(super) fn business_differences(
  table: &Table,
  projection: &SchemaProjection,
  existing: &Map<String, Value>,
  incoming: &Map<String, Value>,
  include_details: bool,
) -> Vec<&'static Column> {
  let limit = if include_details { table.columns.len() } else { 1 };
  let mut incoming_json = BTreeMap::new();
  let mut differing = |left: &Map<String, Value>, limit| {
    table
      .columns
      .iter()
      .filter(|c| c.name != "updated" && !projection.missing.contains(&c.name))
      .filter(|c| {
        !same_projected_field(table, c, &left[c.name], &incoming[c.name], &mut incoming_json)
      })
      .take(limit)
      .collect::<Vec<_>>()
  };
  let raw = differing(existing, limit);
  if raw.is_empty() {
    return raw;
  }
  // 与发布相同的旧值规范仅在内存中进行；不可规范的本机行仍保留为冲突。
  let mut local = existing.clone();
  if normalize_export_record(table, &mut local).is_err() {
    return raw;
  }
  let shifted =
    table.kind == TableKind::HardChallenge && compatible_challenge_period_shift(&local, incoming);
  // 候选平移必须检查全部剩余业务字段，不能因为明细已满就把真实差异略过。
  let mut fields = differing(&local, if shifted { table.columns.len() } else { limit });
  if shifted && fields.iter().all(|column| matches!(column.name, "startTime" | "endTime")) {
    fields.clear();
  }
  fields.truncate(limit);
  fields
}

/// 祈愿名称仅接受随应用附带的词条，不把备份里任意的名称文本转交给 WebView。
/// @since Beta v0.14.2
fn is_catalog_wish_name(name: &str) -> bool {
  /// 应用图鉴中用于冲突展示的唯一字段。
  /// @since Beta v0.14.2
  #[derive(serde::Deserialize)]
  struct WikiName {
    name: String,
  }
  static NAMES: std::sync::LazyLock<HashSet<String>> = std::sync::LazyLock::new(|| {
    [
      include_str!("../../../../src/data/app/character.json"),
      include_str!("../../../../src/data/app/weapon.json"),
    ]
    .into_iter()
    .flat_map(|json| serde_json::from_str::<Vec<WikiName>>(json).unwrap_or_default())
    .map(|entry| entry.name)
    .collect()
  });
  name.len() <= MAX_CONFLICT_NAME_BYTES && NAMES.contains(name)
}

/// 将明确许可且形状受限的业务标量投影到 IPC；本机旧数据同样不能跳过此约束。
/// @since Beta v0.14.2
fn conflict_value(table: &Table, column: &Column, value: &Value) -> Option<SyncConflictValue> {
  use SyncConflictValue::{Boolean, Integer, Text, Unset};
  let text = || value.as_str().map(|s| Text(s.to_owned()));
  let bounded_int = |max| value.as_i64().filter(|n| (0..=max).contains(n)).map(Integer);
  match (table.kind, column.name) {
    (TableKind::GachaRecords, "uid") if digits(value, 20) => text(),
    (TableKind::GachaRecords, "gachaType" | "uigfType" | "count") if digits(value, 12) => text(),
    (TableKind::GachaRecords, "itemId") if digits(value, 16) => text(),
    (TableKind::GachaRecords, "name") if value.as_str().is_some_and(is_catalog_wish_name) => text(),
    (TableKind::GachaRecords, "type") if matches!(value.as_str(), Some("角色" | "武器")) => {
      text()
    }
    (TableKind::GachaRecords, "rank") if matches!(value.as_str(), Some("3" | "4" | "5")) => text(),
    (TableKind::GachaRecords, "time") | (_, "startTime" | "endTime") if date(value) => text(),
    (TableKind::SpiralAbyss, "totalBattleTimes" | "totalWinTimes") => bounded_int(1_000_000),
    (TableKind::SpiralAbyss, "totalStar") => bounded_int(1_000),
    (TableKind::SpiralAbyss, "maxFloor" | "skippedFloor")
      if value.as_str().is_some_and(|s| {
        s.is_empty()
          || (s.len() <= 8
            && s
              .split('-')
              .all(|p| !p.is_empty() && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit())))
      }) =>
    {
      text()
    }
    (TableKind::SpiralAbyss, "isUnlock") | (TableKind::RoleCombat, "hasData" | "hasDetailData") => {
      match value.as_i64() {
        Some(0) => Some(Boolean(false)),
        Some(1) => Some(Boolean(true)),
        _ => None,
      }
    }
    (TableKind::GachaRecords, "itemId" | "type" | "rank")
    | (TableKind::SpiralAbyss, "skippedFloor")
      if value.is_null()
        || wish_missing_text(table, column.name)
          .is_some_and(|missing| value.as_str() == Some(missing)) =>
    {
      Some(Unset)
    }
    _ => None,
  }
}

/// 标识信息来自已通过完整校验的快照，差异值仅限白名单标量；不能用明细重建原记录。
/// @since Beta v0.14.2
pub(super) fn conflict_detail(
  table: &Table,
  fields: &[&Column],
  existing: &Map<String, Value>,
  incoming: &Map<String, Value>,
) -> SyncConflictDetail {
  let is_wish = table.kind == TableKind::GachaRecords;
  let changes = fields
    .iter()
    .map(|field| SyncConflictChange {
      field: field.name,
      values: conflict_value(table, field, &existing[field.name])
        .zip(conflict_value(table, field, &incoming[field.name]))
        .map(|(local, snapshot)| SyncConflictValues { local, snapshot }),
    })
    .collect();
  SyncConflictDetail {
    table: table.name,
    uid: incoming["uid"].as_str().unwrap().to_owned(),
    id: if is_wish {
      incoming["id"].as_str().unwrap().to_owned()
    } else {
      incoming["id"].as_i64().unwrap().to_string()
    },
    time: incoming[if is_wish { "time" } else { "startTime" }].as_str().unwrap().to_owned(),
    end_time: incoming.get("endTime").and_then(Value::as_str).map(str::to_owned),
    record_baseline: super::SyncChallengeTable::from_table(table)
      .map(|_| conflict_record_baseline(table, existing)),
    changes,
  }
}

/// 对单条高难冲突取域分离基线；摘要覆盖完整本机同步投影，包括 updated 和阵容外链。
/// @since Beta v0.14.2
pub(super) fn conflict_record_baseline(table: &Table, existing: &Map<String, Value>) -> String {
  let uid = existing.get("uid").and_then(Value::as_str).unwrap_or_default();
  let id = if table.kind == TableKind::GachaRecords {
    existing.get("id").and_then(Value::as_str).unwrap_or_default().to_owned()
  } else {
    existing.get("id").and_then(Value::as_i64).unwrap_or_default().to_string()
  };
  let mut digest = Sha256::new();
  digest.update(b"TeyvatGuide/conflict-record/v1\0");
  for value in [table.name.as_bytes(), uid.as_bytes(), id.as_bytes()] {
    digest.update((value.len() as u64).to_be_bytes());
    digest.update(value);
  }
  for column in table.columns {
    digest.update((column.name.len() as u64).to_be_bytes());
    digest.update(column.name.as_bytes());
    let encoded = serde_json::to_vec(&existing[column.name]).unwrap_or_default();
    digest.update((encoded.len() as u64).to_be_bytes());
    digest.update(encoded);
  }
  hex::encode(digest.finalize())
}

/// 对完整本机同步投影取摘要；保留原始 updated、JSON 与本机阵容外链的变化。
/// @since Beta v0.14.2
pub(super) fn conflict_row_hash(
  table: &Table,
  existing: &Map<String, Value>,
) -> Result<[u8; 32], String> {
  let values: Vec<_> = table.columns.iter().map(|column| &existing[column.name]).collect();
  let encoded = serde_json::to_vec(&values).map_err(|_| DATABASE.to_string())?;
  Ok(Sha256::digest(encoded).into())
}

/// 排序行摘要使基线与快照行次序无关；表名、数量和域标记防止跨集合混用。
/// @since Beta v0.14.2
pub(super) fn conflict_baseline(table: &Table, mut rows: Vec<[u8; 32]>) -> String {
  rows.sort_unstable();
  let mut digest = Sha256::new();
  digest.update(b"TeyvatGuide/conflicts/v1\0");
  digest.update(table.name.as_bytes());
  digest.update((rows.len() as u64).to_be_bytes());
  for row in rows {
    digest.update(row);
  }
  hex::encode(digest.finalize())
}
