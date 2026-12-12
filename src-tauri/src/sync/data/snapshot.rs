//! 完整快照与四表记录的业务校验及重复主键检查。
//! @since Beta v0.14.2

use super::TableKind;
use super::abyss::{ABYSS_RANK_FIELDS, abyss_floor, abyss_rank};
use super::challenge::{ChallengeIssue, ChallengeObject, ChallengeRule};
use super::combat::{combat_detail, combat_stat};
use super::decode::{DecodeBudget, JsonShape, parse_bounded_json};
use super::value::{array, date, digits, number, safe_text};
use super::{
  INVALID, Kind, LEGACY_CHALLENGE, LIMIT, MAX_FIELD_BYTES, MAX_ROWS, MAX_SAFE_INTEGER,
  MAX_SNAPSHOT_BYTES, MAX_SNAPSHOT_NODES, Records, SNAPSHOT_VERSION, TABLES, Table,
  UNSUPPORTED_LINEUP, VERSION_UNSUPPORTED,
};
use serde_json::{Map, Value};
use std::collections::HashSet;

/// 只用白名单字段、固定理由和值类型定位错误，不携带原始键、值或解析器错误。
/// @since Beta v0.14.2
pub(super) enum RecordIssue {
  Field { field: &'static str, reason: &'static str },
  Challenge { field: &'static str, issue: ChallengeIssue },
  Limit,
  UnsupportedLineup,
}

impl From<(&'static str, &'static str)> for RecordIssue {
  /// 保留其他三表既有的字段级错误格式。
  /// @since Beta v0.14.2
  fn from((field, reason): (&'static str, &'static str)) -> Self {
    Self::Field { field, reason }
  }
}

impl RecordIssue {
  /// 格式化固定协议名和可共享的失败理由；不回显数据库、连接或记录数据。
  /// @since Beta v0.14.2
  pub(super) fn message(self, table: &Table) -> String {
    match self {
      Self::Field { field, reason } => {
        format!("SYNC_INVALID：{}.{field}（{reason}）；未更改数据库", table.name)
      }
      Self::Challenge { field, issue } => format!(
        "SYNC_INVALID：{}.{field}{}（{}；实际类型：{}）；未更改数据库",
        table.name, issue.path, issue.reason, issue.observed,
      ),
      Self::Limit => LIMIT.into(),
      Self::UnsupportedLineup => UNSUPPORTED_LINEUP.into(),
    }
  }
}

/// 内嵌 JSON 是数据库列中的文本，解析出的节点仍计入同一快照预算。
/// @since Beta v0.14.2
fn parse_snapshot_field(
  row: &Map<String, Value>,
  field: &'static str,
  budget: &mut DecodeBudget,
) -> Result<Value, RecordIssue> {
  let text = row[field].as_str().ok_or((field, "不是有效的 JSON"))?;
  parse_bounded_json(text, MAX_FIELD_BYTES, JsonShape::Nested, budget).map_err(|error| {
    if error == LIMIT { RecordIssue::Limit } else { (field, "不是有效的 JSON").into() }
  })
}

/// 验证内嵌 JSON，并区分无法解析与结构不兼容。
/// @since Beta v0.14.2
fn validate_json_field(
  row: &Map<String, Value>,
  field: &'static str,
  budget: &mut DecodeBudget,
  validate: impl FnOnce(&Value) -> bool,
) -> Result<(), RecordIssue> {
  let value = parse_snapshot_field(row, field, budget)?;
  if !validate(&value) {
    return Err((field, "JSON 详情的结构或字段值不受支持").into());
  }
  Ok(())
}

/// 按固定同步规则验证危战 JSON，并报告已知子字段路径。
/// @since Beta v0.14.2
fn validate_challenge_json_field(
  row: &Map<String, Value>,
  field: &'static str,
  rule: ChallengeRule,
  budget: &mut DecodeBudget,
) -> Result<(), RecordIssue> {
  let value = parse_snapshot_field(row, field, budget)?;
  rule.validate(&value).map_err(|issue| RecordIssue::Challenge { field, issue })
}

/// 验证四表行的完整结构、范围与所有可渲染字段；只返回首个失败的安全定位信息。
/// @since Beta v0.14.2
pub(super) fn validate_record(
  table: &Table,
  row: &Map<String, Value>,
  budget: &mut DecodeBudget,
) -> Result<(), RecordIssue> {
  let check = |valid, field, reason| {
    if valid { Ok(()) } else { Err(RecordIssue::from((field, reason))) }
  };
  for c in table.columns {
    let value = row.get(c.name).ok_or((c.name, "缺少字段"))?;
    if value.is_null() && c.nullable {
      continue;
    }
    let valid = match c.kind {
      Kind::Text | Kind::Json => value.as_str().is_some_and(|s| s.len() <= MAX_FIELD_BYTES),
      Kind::Integer => value.as_i64().is_some_and(|n| (0..=MAX_SAFE_INTEGER).contains(&n)),
      Kind::Boolean => matches!(value.as_i64(), Some(0 | 1)),
    };
    check(valid, c.name, "字段类型或范围不受支持")?;
  }
  check(row.len() == table.columns.len(), "记录", "包含未知字段")?;
  check(digits(&row["uid"], 20), "uid", "游戏 UID 格式不受支持")?;
  check(date(&row["updated"]), "updated", "日期时间格式不受支持")?;
  if table.kind != TableKind::GachaRecords {
    check(number(&row["id"], 1_000_000_000), "id", "期次编号不受支持")?;
    for field in ["startTime", "endTime"] {
      check(date(&row[field]), field, "日期时间格式不受支持")?;
    }
  }
  match table.kind {
    TableKind::SpiralAbyss => {
      for (field, max) in
        [("totalBattleTimes", 1_000_000), ("totalWinTimes", 1_000_000), ("totalStar", 1_000)]
      {
        check(number(&row[field], max), field, "数值范围不受支持")?;
      }
      check(safe_text(&row["maxFloor"]), "maxFloor", "文本格式不受支持")?;
      check(
        row["skippedFloor"].is_null() || safe_text(&row["skippedFloor"]),
        "skippedFloor",
        "文本格式不受支持",
      )?;
      for field in ABYSS_RANK_FIELDS {
        validate_json_field(row, field, budget, |v| array(v, abyss_rank))?;
      }
      validate_json_field(row, "floors", budget, |v| array(v, abyss_floor))
    }
    TableKind::RoleCombat => {
      let detail = parse_snapshot_field(row, "detail", budget)?;
      if detail.get("lineup_link").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
        return Err(RecordIssue::UnsupportedLineup);
      }
      validate_json_field(row, "stat", budget, combat_stat)?;
      check(combat_detail(&detail), "detail", "JSON 详情的结构或字段值不受支持")
    }
    TableKind::HardChallenge => {
      check(safe_text(&row["name"]), "name", "文本格式不受支持")?;
      let mode = ChallengeRule::Object(ChallengeObject::Mode);
      validate_challenge_json_field(row, "single", mode, budget)?;
      validate_challenge_json_field(row, "mp", mode, budget)?;
      validate_challenge_json_field(
        row,
        "blings",
        ChallengeRule::Objects(ChallengeObject::Bling),
        budget,
      )
    }
    TableKind::GachaRecords => {
      for (field, max) in [("id", 32), ("gachaType", 12), ("uigfType", 12), ("count", 12)] {
        check(digits(&row[field], max), field, "数字文本格式不受支持")?;
      }
      check(date(&row["time"]), "time", "日期时间格式不受支持")?;
      check(
        row["itemId"].is_null() || digits(&row["itemId"], 16),
        "itemId",
        "道具 ID 格式不受支持",
      )?;
      check(safe_text(&row["name"]), "name", "文本格式不受支持")?;
      check(row["type"].is_null() || safe_text(&row["type"]), "type", "文本格式不受支持")?;
      check(
        row["rank"].is_null() || matches!(row["rank"].as_str(), Some("3" | "4" | "5")),
        "rank",
        "星级不受支持",
      )
    }
  }
}

/// 校验固定 v3 快照、所有记录和重复主键；失败时不访问数据库。
/// @since Beta v0.14.2
pub(super) fn validate_snapshot(snapshot: &str) -> Result<Records, String> {
  validate_snapshot_with_limits(snapshot, MAX_SNAPSHOT_NODES, MAX_ROWS)
}

/// 用同一预算读取外层及所有内嵌 JSON，不重新扫描已拒绝的外层结构。
/// 不依赖业务快照的字段顺序。
/// @since Beta v0.14.2
pub(super) fn validate_snapshot_with_limits(
  snapshot: &str,
  max_nodes: usize,
  max_rows: usize,
) -> Result<Records, String> {
  let mut budget = DecodeBudget::new(max_nodes, max_rows);
  let root = parse_bounded_json(snapshot, MAX_SNAPSHOT_BYTES, JsonShape::Snapshot, &mut budget)?;
  match root.get("version").and_then(Value::as_u64) {
    Some(SNAPSHOT_VERSION) => {}
    Some(_) => return Err(VERSION_UNSUPPORTED.into()),
    None => return Err(INVALID.into()),
  }
  decode_records(root, &mut budget)
}

/// 固定 v3 共用四表结构和白名单。
/// @since Beta v0.14.2
pub(super) fn decode_records(
  mut root: Value,
  budget: &mut DecodeBudget,
) -> Result<Records, String> {
  let mut tables = match root.get_mut("tables").map(Value::take) {
    Some(Value::Object(tables)) if tables.len() == TABLES.len() => tables,
    _ => return Err(INVALID.into()),
  };
  let mut records = Vec::with_capacity(TABLES.len());
  for table in TABLES {
    let Some(Value::Array(rows)) = tables.remove(table.name) else {
      return Err(INVALID.into());
    };
    let mut keys = HashSet::new();
    let mut result = Vec::with_capacity(rows.len());
    for value in rows {
      let Value::Object(row) = value else {
        return Err(INVALID.into());
      };
      if table.kind == TableKind::HardChallenge
        && ["single", "mp", "blings"].iter().any(|field| {
          row
            .get(*field)
            .is_some_and(|v| v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty()))
        })
      {
        // SQLite v2 迁移仅补列；当前客户端会隔离缺少详情的记录，不将 NULL 解释为无挑战。
        return Err(LEGACY_CHALLENGE.into());
      }
      validate_record(table, &row, budget).map_err(|issue| issue.message(table))?;
      let id = if table.kind == TableKind::GachaRecords {
        row["id"].as_str().unwrap().to_owned()
      } else {
        row["id"].as_i64().unwrap().to_string()
      };
      let uid =
        if table.kind == TableKind::GachaRecords { "" } else { row["uid"].as_str().unwrap() };
      if !keys.insert((uid.to_owned(), id)) {
        return Err(INVALID.into());
      }
      result.push(row);
    }
    records.push(result);
  }
  Ok(records)
}
