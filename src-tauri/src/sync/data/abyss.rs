//! 深境螺旋排名、角色、半场和楼层的同步校验。
//! @since Beta v0.14.2

use super::value::{array, date, number, numbers, object, optional_field, safe_image, safe_text};
use serde_json::Value;

pub(super) const ABYSS_RANK_FIELDS: [&str; 6] = [
  "revealRank",
  "defeatRank",
  "damageRank",
  "takeDamageRank",
  "normalSkillRank",
  "energySkillRank",
];

/// 验证深渊排行中的角色；允许接口缺省星级。
/// @since Beta v0.14.2
pub(super) fn abyss_rank(value: &Value) -> bool {
  let Some(o) = object(value, &["id", "value"], &["star"]) else {
    return false;
  };
  numbers(o, &["id", "value"], 1_000_000_000) && optional_field(o.get("star"), |v| number(v, 5))
}

/// 验证深渊角色条目。
/// @since Beta v0.14.2
fn abyss_character(value: &Value) -> bool {
  let Some(o) = object(value, &["id", "level", "star"], &[]) else {
    return false;
  };
  number(&o["id"], 1_000_000_000) && number(&o["level"], 1_000) && number(&o["star"], 5)
}

/// 验证深渊怪物及受限的静态图像。
/// @since Beta v0.14.2
fn abyss_monster(value: &Value) -> bool {
  let Some(o) = object(value, &["name", "icon", "level"], &[]) else {
    return false;
  };
  safe_text(&o["name"]) && safe_image(&o["icon"]) && number(&o["level"], 1_000)
}

/// 验证深渊战斗详情和可选历史怪物字段。
/// @since Beta v0.14.2
fn abyss_battle(value: &Value) -> bool {
  let Some(o) = object(value, &["time", "characters"], &["monsters"]) else {
    return false;
  };
  date(&o["time"])
    && array(&o["characters"], abyss_character)
    && o.get("monsters").is_none_or(|v| array(v, abyss_monster))
}

/// 验证深渊关卡和可选战斗。
/// @since Beta v0.14.2
fn abyss_level(value: &Value) -> bool {
  let Some(o) = object(value, &["id", "winStar", "maxStar"], &["upBattle", "downBattle"]) else {
    return false;
  };
  number(&o["id"], 100)
    && number(&o["winStar"], 3)
    && number(&o["maxStar"], 3)
    && o["winStar"].as_f64() <= o["maxStar"].as_f64()
    && o.get("upBattle").is_none_or(abyss_battle)
    && o.get("downBattle").is_none_or(abyss_battle)
}

/// 验证深渊楼层。
/// @since Beta v0.14.2
pub(super) fn abyss_floor(value: &Value) -> bool {
  let Some(o) = object(value, &["id", "isUnlock", "winStar", "maxStar", "levels"], &["buff"])
  else {
    return false;
  };
  number(&o["id"], 100)
    && number(&o["isUnlock"], 1)
    && number(&o["winStar"], 36)
    && number(&o["maxStar"], 36)
    && o["winStar"].as_f64() <= o["maxStar"].as_f64()
    && array(&o["levels"], abyss_level)
    && o.get("buff").is_none_or(|v| array(v, safe_text))
}
