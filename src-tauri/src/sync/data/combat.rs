//! 幻想真境剧诗统计、角色、回合和详情的同步校验。
//! @since Beta v0.14.2

use super::MAX_ARRAY;
use super::value::{
  array, digits, integer_number, marked_game_text, number, numbers, object, safe_image, safe_text,
};
use chrono::{DateTime, Datelike, Utc};
use serde_json::Value;

/// 将有界的完成时间文本解析为可表示的 UTC 时间；仅供缺失日期的校验。
/// @since Beta v0.14.2
fn combat_finish_timestamp_utc(timestamp: &Value) -> Option<DateTime<Utc>> {
  if !digits(timestamp, 15) {
    return None;
  }
  let date = DateTime::<Utc>::from_timestamp(timestamp.as_str()?.parse().ok()?, 0)?;
  (date.year() <= 9999).then_some(date)
}

const OPTIONAL_COMBAT_STATS: [&str; 3] = ["coin_num", "avatar_bonus_num", "rent_cnt"];

pub(super) const COMBAT_FIGHT_SUMMARIES: [&str; 4] =
  ["max_defeat_avatar", "max_damage_avatar", "max_take_damage_avatar", "total_coin_consumed"];

/// 验证剧诗统计数据；历史非月谕记录可缺失月谕计数，月谕记录必须携带该字段。
/// @since Beta v0.14.2
pub(super) fn combat_stat(value: &Value) -> bool {
  let Some(o) = object(
    value,
    &["difficulty_id", "max_round_id", "heraldry", "get_medal_round_list", "medal_num"],
    &[
      "tarot_finished_cnt",
      OPTIONAL_COMBAT_STATS[0],
      OPTIONAL_COMBAT_STATS[1],
      OPTIONAL_COMBAT_STATS[2],
    ],
  ) else {
    return false;
  };
  let difficulty = integer_number(&o["difficulty_id"], 5);
  let tarot_valid = match difficulty {
    Some(5) => o.get("tarot_finished_cnt").is_some_and(|value| number(value, 1_000_000)),
    Some(0..=4) => o.get("tarot_finished_cnt").is_none_or(|value| number(value, 1_000_000)),
    _ => false,
  };
  numbers(o, &["max_round_id", "heraldry", "medal_num"], 1_000_000)
    && tarot_valid
    && OPTIONAL_COMBAT_STATS.iter().all(|key| o.get(*key).is_none_or(|v| number(v, 1_000_000)))
    && array(&o["get_medal_round_list"], |v| number(v, 1))
}

/// 验证剧诗角色。
/// @since Beta v0.14.2
fn combat_avatar(value: &Value) -> bool {
  let Some(o) = object(
    value,
    &["avatar_id", "avatar_type", "name", "element", "image", "level", "rarity"],
    &[],
  ) else {
    return false;
  };
  number(&o["avatar_id"], 1_000_000_000)
    && number(&o["avatar_type"], 3)
    && safe_text(&o["name"])
    && safe_text(&o["element"])
    && safe_image(&o["image"])
    && number(&o["level"], 1_000)
    && number(&o["rarity"], 5)
}

/// 验证剧诗角色统计摘要；允许省略图标但不能跨过图片白名单。
/// @since Beta v0.14.2
fn combat_avatar_mini(value: &Value) -> bool {
  let Some(o) = object(value, &["avatar_id", "value"], &["rarity", "avatar_icon"]) else {
    return false;
  };
  number(&o["avatar_id"], 1_000_000_000)
    && o.get("avatar_icon").is_none_or(safe_image)
    && (safe_text(&o["value"]) || number(&o["value"], 1_000_000_000))
    && o.get("rarity").is_none_or(|v| number(v, 5))
}

/// 验证可能为空的角色统计摘要。
/// @since Beta v0.14.2
fn combat_avatar_or_null(value: &Value) -> bool {
  value.is_null() || combat_avatar_mini(value)
}

/// 验证剧诗战斗统计；缺失摘要和最短队伍保持历史缺失，显式空值仍有效。
/// @since Beta v0.14.2
fn combat_fight(value: &Value) -> bool {
  let Some(o) = object(
    value,
    &["total_use_time", "is_show_battle_stats"],
    &[
      COMBAT_FIGHT_SUMMARIES[0],
      COMBAT_FIGHT_SUMMARIES[1],
      COMBAT_FIGHT_SUMMARIES[2],
      COMBAT_FIGHT_SUMMARIES[3],
      "shortest_avatar_list",
    ],
  ) else {
    return false;
  };
  COMBAT_FIGHT_SUMMARIES.iter().all(|key| o.get(*key).is_none_or(combat_avatar_or_null))
    && o
      .get("shortest_avatar_list")
      .is_none_or(|value| value.is_null() || array(value, combat_avatar_mini))
    && number(&o["total_use_time"], 1_000_000)
    && o["is_show_battle_stats"].is_boolean()
}

/// 验证剧诗卡片；允许省略描述和加强标记，不允许改用 null 或其他类型。
/// @since Beta v0.14.2
fn combat_card(value: &Value) -> bool {
  let Some(o) = object(value, &["icon", "name", "id"], &["desc", "is_enhanced"]) else {
    return false;
  };
  safe_image(&o["icon"])
    && safe_text(&o["name"])
    && o.get("desc").is_none_or(combat_display_text)
    && o.get("is_enhanced").is_none_or(Value::is_boolean)
    && number(&o["id"], 1_000_000_000)
}

/// 验证剧诗增益效果及官方游戏内词条元数据；词条不是可导航 URL。
/// @since Beta v0.14.2
pub(super) fn combat_effect(value: &Value) -> bool {
  let Some(o) = object(value, &["icon", "name", "desc"], &["links"]) else {
    return false;
  };
  safe_image(&o["icon"])
    && combat_display_text(&o["name"])
    && combat_display_text(&o["desc"])
    && o.get("links").is_none_or(combat_effect_links)
}

/// 验证有界的数字词条字典；只保存 ID、名称和纯游戏文本，不接受外部链接字段。
/// @since Beta v0.14.2
fn combat_effect_links(value: &Value) -> bool {
  let Some(links) = value.as_object() else { return false };
  links.len() <= MAX_ARRAY
    && links.iter().all(|(key, value)| {
      let Some(link) = object(value, &["id", "name", "desc"], &[]) else { return false };
      !key.is_empty()
        && key.len() <= 20
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && number(&link["id"], 1_000_000_000)
        && safe_text(&link["name"])
        && safe_text(&link["desc"])
    })
}

/// 验证已知展示位置的词条和短颜色文本。
/// @since Beta v0.14.2
fn combat_display_text(value: &Value) -> bool {
  marked_game_text(value, true)
}

/// 普通助益与辉彩祝福都可能没有效果列表；保留缺失、null 和实际列表的区别。
/// @since Beta v0.14.2
fn combat_buff(value: &Value, allow_card: bool) -> bool {
  let fields = if allow_card {
    object(value, &["name", "icon"], &["level", "level_effect", "id", "desc", "is_enhanced"])
  } else {
    object(value, &["name", "icon", "level"], &["level_effect"])
  };
  let Some(o) = fields else { return false };
  // 胡桃的等级型助益可能同时带卡片字段，描述可为 null；纯卡片必须有 ID 和描述。
  let has_level = o.contains_key("level");
  safe_text(&o["name"])
    && safe_image(&o["icon"])
    && (has_level || (o.contains_key("id") && o.contains_key("desc")))
    && o.get("level").is_none_or(|v| number(v, 1_000))
    && o.get("id").is_none_or(|v| number(v, 1_000_000_000))
    && o.get("is_enhanced").is_none_or(Value::is_boolean)
    && o.get("desc").is_none_or(|v| (has_level && v.is_null()) || combat_display_text(v))
    && o.get("level_effect").is_none_or(|v| v.is_null() || array(v, combat_effect))
}

/// 验证剧诗总体增益。
/// @since Beta v0.14.2
fn combat_splendour(value: &Value) -> bool {
  let Some(o) = object(value, &["summary", "buffs"], &[]) else {
    return false;
  };
  let Some(summary) = object(&o["summary"], &["total_level", "desc"], &[]) else {
    return false;
  };
  number(&summary["total_level"], 1_000)
    && combat_display_text(&summary["desc"])
    && array(&o["buffs"], |buff| combat_buff(buff, false))
}

/// 验证剧诗敌人。
/// @since Beta v0.14.2
fn combat_enemy(value: &Value) -> bool {
  let Some(o) = object(value, &["name", "icon", "level"], &[]) else {
    return false;
  };
  safe_text(&o["name"]) && safe_image(&o["icon"]) && number(&o["level"], 1_000)
}

/// 验证游戏日期结构。
/// @since Beta v0.14.2
fn game_date(value: &Value) -> bool {
  let Some(o) = object(value, &["year", "month", "day", "hour", "minute", "second"], &[]) else {
    return false;
  };
  numbers(o, &["year"], 9999)
    && number(&o["month"], 12)
    && number(&o["day"], 31)
    && number(&o["hour"], 23)
    && number(&o["minute"], 59)
    && number(&o["second"], 59)
}

/// 验证剧诗每一幕；非月谕记录可双缺月谕字段，显式 -1 只接受明确的 false 标记。
/// @since Beta v0.14.2
#[cfg(test)]
pub(super) fn combat_round(value: &Value) -> bool {
  combat_round_for_difficulty(value, None)
}

/// 按已知难度验证回合字段；仅非月谕难度允许同时缺失两个月谕字段。
/// @since Beta v0.14.2
fn combat_round_for_difficulty(value: &Value, difficulty: Option<i64>) -> bool {
  let Some(o) = object(
    value,
    &["avatars", "choice_cards", "buffs", "is_get_medal", "round_id", "finish_time", "enemies"],
    &["finish_date_time", "splendour_buff", "is_tarot", "tarot_serial_no"],
  ) else {
    return false;
  };
  let lunar_fields_valid = match (o.get("is_tarot"), o.get("tarot_serial_no")) {
    (None, None) => difficulty.is_some_and(|value| (0..=4).contains(&value)),
    (Some(is_tarot), Some(serial)) if is_tarot.is_boolean() => {
      if is_tarot.as_bool() == Some(true) {
        number(serial, 1_000)
      } else {
        number(serial, 1_000) || serial.as_i64() == Some(-1)
      }
    }
    _ => false,
  };
  let finish_date_valid = o
    .get("finish_date_time")
    .filter(|date| !date.is_null())
    .map_or_else(|| combat_finish_timestamp_utc(&o["finish_time"]).is_some(), game_date);
  array(&o["avatars"], combat_avatar)
    && array(&o["choice_cards"], combat_card)
    && array(&o["buffs"], |buff| combat_buff(buff, true))
    && o["is_get_medal"].is_boolean()
    && number(&o["round_id"], 1_000)
    && digits(&o["finish_time"], 15)
    && finish_date_valid
    && array(&o["enemies"], combat_enemy)
    && o.get("splendour_buff").is_none_or(|v| v.is_null() || combat_splendour(v))
    && lunar_fields_valid
}

/// 缺少详情统计时仅用概况判断回合难度，不补写统计或接收外部阵容链接。
/// @since Beta v0.14.2
pub(super) fn combat_detail(value: &Value, stat: &Value) -> bool {
  let Some(o) = object(
    value,
    &["rounds_data", "lineup_link", "backup_avatars", "fight_statisic"],
    &["detail_stat"],
  ) else {
    return false;
  };
  let detail_stat = o.get("detail_stat").filter(|v| !v.is_null());
  let difficulty =
    detail_stat.unwrap_or(stat).get("difficulty_id").and_then(|v| integer_number(v, 5));
  detail_stat.is_none_or(combat_stat)
    && array(&o["rounds_data"], |round| combat_round_for_difficulty(round, difficulty))
    && o["lineup_link"].as_str() == Some("")
    && array(&o["backup_avatars"], combat_avatar)
    && combat_fight(&o["fight_statisic"])
}
