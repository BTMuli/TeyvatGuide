//! 仅在内存同步副本中规范化已知旧字段与图片。
//! @since Beta v0.14.2

use super::TableKind;
use super::challenge::{ChallengeIssue, ChallengeObject, ChallengeReason, ChallengeRule};
use super::decode::parse_json;
use super::snapshot::RecordIssue;
use super::value::safe_image;
use super::{IMAGE_PLACEHOLDER, INVALID, LEGACY_CHALLENGE, MAX_FIELD_BYTES, Table};
use serde_json::{Map, Value};

/// 构造固定 v3 的本机同步副本；不修改数据库，也不用于外部解码。
/// @since Beta v0.14.2
pub(super) fn normalize_export_record(
  table: &Table,
  row: &mut Map<String, Value>,
) -> Result<(), String> {
  let columns: &[&str] = match table.kind {
    TableKind::GachaRecords => {
      normalize_legacy_wish_fields(row);
      return Ok(());
    }
    TableKind::SpiralAbyss => &["floors"],
    TableKind::RoleCombat => &["stat", "detail"],
    TableKind::HardChallenge => &["single", "mp", "blings"],
  };
  for &column in columns {
    let invalid_column =
      || format!("SYNC_INVALID：{}.{column} 数据格式不受支持；未更改数据库", table.name);
    let raw = row.get_mut(column).ok_or_else(invalid_column)?;
    if table.kind == TableKind::HardChallenge
      && (raw.is_null() || raw.as_str().is_some_and(|text| text.trim().is_empty()))
    {
      return Err(LEGACY_CHALLENGE.into());
    }
    let text = raw.as_str().ok_or_else(invalid_column)?;
    let mut value = parse_json(text, MAX_FIELD_BYTES)
      .map_err(|error| if error == INVALID { invalid_column() } else { error })?;
    let mut changed = false;
    if table.kind == TableKind::SpiralAbyss {
      changed |= normalize_abyss_optional_details(&mut value);
    } else if table.kind == TableKind::RoleCombat && column == "detail" {
      let detail = value.as_object_mut().ok_or_else(invalid_column)?;
      // 阵容外链不属于可同步的战绩；字段缺失、为空或类型变化时同样不传原值。
      if detail.get("lineup_link").and_then(Value::as_str) != Some("") {
        detail.insert("lineup_link".into(), Value::String(String::new()));
        changed = true;
      }
      changed |= fill_missing_combat_avatar_images(detail.get_mut("backup_avatars"));
      changed |= normalize_legacy_combat_rounds(detail);
    } else if table.kind == TableKind::HardChallenge && matches!(column, "single" | "mp") {
      let Some(challenge) = value.as_object_mut() else {
        return Err(
          RecordIssue::Challenge {
            field: column,
            issue: ChallengeIssue::at_value(ChallengeReason::Object, &value),
          }
          .message(table),
        );
      };
      changed |= normalize_legacy_challenge_dps(challenge);
      changed |= ChallengeObject::Mode.project(&mut value);
    } else if table.kind == TableKind::HardChallenge && column == "blings" {
      changed |= ChallengeRule::Objects(ChallengeObject::Bling).project(&mut value);
    }
    changed |= replace_unsupported_export_images(&mut value);
    if changed {
      *raw = Value::String(serde_json::to_string(&value).map_err(|_| invalid_column())?);
    }
  }
  Ok(())
}

/// 旧写入器留下字面 `null`、`undefined`、默认数量 `1.0`，旧 UIGF 还允许空 ID 和空星级。
/// 只转换本机同步副本，不修改原 SQLite 行或外部快照。
/// @since Beta v0.14.2
fn normalize_legacy_wish_fields(row: &mut Map<String, Value>) {
  for field in ["itemId", "type", "rank"] {
    let text = row.get(field).and_then(Value::as_str);
    if text == Some("null") || (field != "type" && text == Some("")) {
      row.insert(field.into(), Value::Null);
    }
  }
  if row.get("name").is_some_and(missing_wish_name) {
    row.insert("name".into(), Value::String(String::new()));
  }
  if matches!(row.get("count").and_then(Value::as_str), Some("null" | "1.0")) {
    row.insert("count".into(), Value::String("1".into()));
  }
}

/// 缺名只有这三种已知形式；尤其不要吞掉其他文本或覆盖非空名称。
/// @since Beta v0.14.2
pub(super) fn missing_wish_name(value: &Value) -> bool {
  value.is_null() || matches!(value.as_str(), Some("" | "undefined"))
}

/// 祈愿空值在接收库使用旧写入器的文本表示，供预检和原有 UIGF 导出直接读取。
/// @since Beta v0.14.2
pub(super) fn wish_missing_text(table: &Table, column: &str) -> Option<&'static str> {
  match (table.kind, column) {
    (TableKind::GachaRecords, "itemId") => Some(""),
    (TableKind::GachaRecords, "type" | "rank") => Some("null"),
    _ => None,
  }
}

/// 深渊的半场或怪物列表为空时用省略表示；保留缺少图片的怪物，以本地图补齐图标。
/// @since Beta v0.14.2
fn normalize_abyss_optional_details(value: &mut Value) -> bool {
  let Some(floors) = value.as_array_mut() else { return false };
  let mut changed = false;
  for floor in floors {
    let Some(levels) = floor.get_mut("levels").and_then(Value::as_array_mut) else { continue };
    for level in levels {
      let Some(level) = level.as_object_mut() else { continue };
      for field in ["upBattle", "downBattle"] {
        if level.get(field).is_some_and(Value::is_null) {
          level.remove(field);
          changed = true;
        } else if let Some(battle) = level.get_mut(field).and_then(Value::as_object_mut) {
          if battle.get("monsters").is_some_and(Value::is_null) {
            battle.remove("monsters");
            changed = true;
          } else {
            changed |= fill_missing_monster_icons(battle.get_mut("monsters"));
          }
        }
      }
    }
  }
  changed
}

/// 仅补已知历史怪物列表中缺失的图标键；不补造条目、不改现有图片。
/// @since Beta v0.14.2
fn fill_missing_monster_icons(value: Option<&mut Value>) -> bool {
  let Some(monsters) = value.and_then(Value::as_array_mut) else { return false };
  let mut changed = false;
  for monster in monsters.iter_mut().filter_map(Value::as_object_mut) {
    if !monster.contains_key("icon") {
      monster.insert("icon".into(), Value::String(IMAGE_PLACEHOLDER.into()));
      changed = true;
    }
  }
  changed
}

/// 胡桃允许角色不带图标；仅为本机同步副本中的角色补缺省图片字段。
/// @since Beta v0.14.2
fn fill_missing_combat_avatar_images(value: Option<&mut Value>) -> bool {
  let Some(avatars) = value.and_then(Value::as_array_mut) else { return false };
  let mut changed = false;
  for avatar in avatars.iter_mut().filter_map(Value::as_object_mut) {
    if !avatar.contains_key("image") {
      avatar.insert("image".into(), Value::String(IMAGE_PLACEHOLDER.into()));
      changed = true;
    }
  }
  changed
}

/// 投影已知旧回合字段，并保留历史缺失的业务字段；只转换时间的等价文本编码。
/// @since Beta v0.14.2
fn normalize_legacy_combat_rounds(detail: &mut Map<String, Value>) -> bool {
  let Some(rounds) = detail.get_mut("rounds_data").and_then(Value::as_array_mut) else {
    return false;
  };
  let mut changed = false;
  for round in rounds.iter_mut().filter_map(Value::as_object_mut) {
    if let Some(timestamp) = round.get("finish_time").and_then(Value::as_u64)
      && timestamp <= 999_999_999_999_999
    {
      round.insert("finish_time".into(), Value::String(timestamp.to_string()));
      changed = true;
    }
    changed |= fill_missing_monster_icons(round.get_mut("enemies"));
    changed |= fill_missing_combat_avatar_images(round.get_mut("avatars"));
  }
  changed
}

/// 旧危战队伍摘要可能用 JSON 数字存储 DPS，转为文本表示供同步接收。
/// 不猜测缺失值、不改动其他路径，也不将布尔值或对象视为成绩。
/// @since Beta v0.14.2
fn normalize_legacy_challenge_dps(challenge: &mut Map<String, Value>) -> bool {
  let Some(battles) = challenge.get_mut("challenge").and_then(Value::as_array_mut) else {
    return false;
  };
  let mut changed = false;
  for battle in battles {
    let Some(avatars) = battle.get_mut("best_avatar").and_then(Value::as_array_mut) else {
      continue;
    };
    for avatar in avatars {
      if let Some(dps @ Value::Number(_)) = avatar.get_mut("dps") {
        *dps = Value::String(dps.to_string());
        changed = true;
      }
    }
  }
  changed
}

/// 仅处理已选战绩 JSON 列中已知的图片键，未受信任的图片不进入快照。
/// @since Beta v0.14.2
fn replace_unsupported_export_images(value: &mut Value) -> bool {
  match value {
    Value::Array(items) => {
      let mut changed = false;
      for item in items {
        changed |= replace_unsupported_export_images(item);
      }
      changed
    }
    Value::Object(fields) => {
      let mut changed = false;
      for (key, value) in fields {
        if matches!(key.as_str(), "icon" | "image" | "side_icon" | "avatar_icon") {
          if (value.is_string() || value.is_null()) && !safe_image(value) {
            *value = Value::String(IMAGE_PLACEHOLDER.into());
            changed = true;
          }
        } else {
          changed |= replace_unsupported_export_images(value);
        }
      }
      changed
    }
    _ => false,
  }
}
