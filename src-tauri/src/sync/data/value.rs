//! 同步字段通用的标量、文本、图片与容器校验。
//! @since Beta v0.14.2

use super::{MAX_ARRAY, MAX_SAFE_INTEGER};
use serde_json::{Map, Value};

/// 无跳层信息在不同深渊表版本中用 NULL 或空串表示。
/// @since Beta v0.14.2
pub(super) fn no_skipped_floor(value: &Value) -> bool {
  value.is_null() || value.as_str() == Some("")
}

/// 检查对象必需字段及可选字段，拒绝其他字段。
/// @since Beta v0.14.2
pub(super) fn object<'a>(
  value: &'a Value,
  required: &[&str],
  optional: &[&str],
) -> Option<&'a Map<String, Value>> {
  let obj = value.as_object()?;
  if required.iter().any(|key| !obj.contains_key(*key))
    || obj.keys().any(|key| !required.contains(&key.as_str()) && !optional.contains(&key.as_str()))
  {
    return None;
  }
  Some(obj)
}

/// 检查数字为指定范围内的安全整数。
/// @since Beta v0.14.2
pub(super) fn number(value: &Value, max: i64) -> bool {
  integer_number(value, max).is_some()
}

/// 读取按客户端数字语义校验的非负整数，兼容整数的浮点表示。
/// @since Beta v0.14.2
pub(super) fn integer_number(value: &Value, max: i64) -> Option<i64> {
  let max = max.min(MAX_SAFE_INTEGER) as f64;
  let n = value.as_f64()?;
  (n.fract() == 0.0 && (0.0..=max).contains(&n)).then_some(n as i64)
}

/// 检查非空 ASCII 十进制标识符，不进行数值转换。
/// @since Beta v0.14.2
pub(super) fn digits(value: &Value, max_len: usize) -> bool {
  value
    .as_str()
    .is_some_and(|s| !s.is_empty() && s.len() <= max_len && s.bytes().all(|b| b.is_ascii_digit()))
}

/// 解析已存储的日期文本，不指定时区。
/// @since Beta v0.14.2
pub(super) fn parse_wall_clock(value: &Value) -> Option<chrono::NaiveDateTime> {
  let text = value.as_str().filter(|text| text.len() == 19)?;
  chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").ok()
}

/// 检查格式化后的实际日期。
/// @since Beta v0.14.2
pub(super) fn date(value: &Value) -> bool {
  parse_wall_clock(value).is_some()
}

/// 检查经 Vue 文本插值展示的内容，禁止游戏链接标记、尖括号和不可见控制字符。
/// @since Beta v0.14.2
fn plain_segment(value: &str) -> bool {
  !value.contains("{LINK#")
    && !value.contains("{/LINK}")
    && value
      .chars()
      .all(|c| !matches!(c, '<' | '>') && (!c.is_control() || matches!(c, '\n' | '\r' | '\t')))
}

/// 仅允许安全的游戏颜色及换行标记，原始文本存储不变。
/// @since Beta v0.14.2
pub(super) fn safe_text(value: &Value) -> bool {
  game_color_text(value, false)
}

/// 在同一组文本长度、颜色嵌套及标记约束下校验已知颜色格式。
/// @since Beta v0.14.2
fn game_color_text(value: &Value, short_colors: bool) -> bool {
  let Some(s) = value.as_str() else {
    return false;
  };
  if s.len() > 16 * 1024 {
    return false;
  }
  let mut remaining = s;
  let mut color_depth = 0;
  while let Some((text, after_open)) = remaining.split_once('<') {
    if !plain_segment(text) {
      return false;
    }
    let Some((tag, rest)) = after_open.split_once('>') else {
      return false;
    };
    if let Some(hex) = tag.strip_prefix("color=#") {
      if color_depth >= 16
        || !(matches!(hex.len(), 6 | 8) || (short_colors && matches!(hex.len(), 3 | 4)))
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
      {
        return false;
      }
      color_depth += 1;
    } else if tag == "/color" {
      if color_depth == 0 {
        return false;
      }
      color_depth -= 1;
    } else if !matches!(tag, "br" | "br/" | "br /") {
      return false;
    }
    remaining = rest;
  }
  color_depth == 0 && plain_segment(remaining)
}

/// 检查原始静态路径段；不接受点段、编码、反斜线、查询、锚点及其他保留字符。
/// @since Beta v0.14.2
fn image_path(path: &str, local: bool) -> bool {
  let segment = |s: &str| {
    !s.is_empty()
      && s.chars().all(|c| {
        c.is_ascii_alphanumeric()
          || matches!(c, '_' | '-')
          || (local && ('\u{4e00}'..='\u{9fff}').contains(&c))
      })
  };
  let mut parts = path.rsplit('/');
  let Some((name, ext)) = parts.next().and_then(|file| file.rsplit_once('.')) else {
    return false;
  };
  segment(name)
    && ["png", "webp", "jpg", "jpeg"].iter().any(|x| ext.eq_ignore_ascii_case(x))
    && parts.all(segment)
}

/// 只匹配静态 CDN 已知的年月日路径，不匹配同主机上的 API 或动态页面。
/// @since Beta v0.14.2
fn dated_image_path(path: &str) -> bool {
  let mut parts = path.split('/');
  let digit_segment = |s: &str, len: usize| s.len() == len && s.bytes().all(|b| b.is_ascii_digit());
  matches!((parts.next(), parts.next(), parts.next(), parts.next(), parts.next()),
    (Some(y), Some(m), Some(d), Some(file), None) if digit_segment(y, 4) && digit_segment(m, 2) &&
      digit_segment(d, 2) && image_path(file, false))
}

/// 匹配养成计算器 CDN 的已知静态图标目录，不接受同活动的 API、页面或任意资源。
/// @since Beta v0.14.2
fn calculator_image_path(path: &str) -> bool {
  let Some(path) = path.strip_prefix("hk4e/e20200928calculate/") else { return false };
  if let Some(path) = path.strip_prefix("static/player/") {
    return image_path(path, false);
  }
  let Some((group, path)) = path.split_once('/') else { return false };
  ["item_icon", "item_avatar_side_icon", "item_monster_icon", "item_role_combat"].iter().any(
    |prefix| {
      group == *prefix
        || group.strip_prefix(prefix).and_then(|suffix| suffix.strip_prefix('_')).is_some_and(
          |suffix| {
            !suffix.is_empty()
              && suffix.len() <= 16
              && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
          },
        )
    },
  ) && image_path(path, false)
}

/// 只允许空图像、应用资源及静态官方 HTTPS 图片；不在同步时加载资源。
/// @since Beta v0.14.2
pub(super) fn safe_image(value: &Value) -> bool {
  let Some(s) = value.as_str() else {
    return false;
  };
  if s.is_empty() {
    return true;
  }
  if s.len() > 512 {
    return false;
  }
  for prefix in ["/WIKI/", "/icon/", "/UI/"] {
    if let Some(path) = s.strip_prefix(prefix) {
      return image_path(path, true);
    }
  }
  // 原始 authority 仅容许精确主机和可选的默认 HTTPS 端口，避免 URL 解析器先做规范化。
  let Some((authority, path)) = s.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
    return false;
  };
  let host = authority.strip_suffix(":443").unwrap_or(authority);
  // 见 propMap.json 的 game_record，以及 birth_calendar.json 的静态资源路径。
  if ["act-webstatic.mihoyo.com", "act-webstatic.hoyoverse.com"]
    .iter()
    .any(|h| host.eq_ignore_ascii_case(h))
  {
    return path
      .strip_prefix("game_record/genshin/")
      .is_some_and(|p| p.contains('/') && image_path(p, false))
      || calculator_image_path(path);
  }
  if ["fastcdn.mihoyo.com", "fastcdn.hoyoverse.com"].iter().any(|h| host.eq_ignore_ascii_case(h)) {
    return path.strip_prefix("static-resource-v2/").is_some_and(dated_image_path);
  }
  host.eq_ignore_ascii_case("webstatic.mihoyo.com")
    && path.strip_prefix("upload/static-resource/").is_some_and(dated_image_path)
}

/// 约束数组大小并验证所有成员。
/// @since Beta v0.14.2
pub(super) fn array(value: &Value, validate: impl FnMut(&Value) -> bool) -> bool {
  value.as_array().is_some_and(|a| a.len() <= MAX_ARRAY && a.iter().all(validate))
}

/// 检查对象中多个非负数字字段。
/// @since Beta v0.14.2
pub(super) fn numbers(obj: &Map<String, Value>, keys: &[&str], max: i64) -> bool {
  keys.iter().all(|key| obj.get(*key).is_some_and(|value| number(value, max)))
}

/// 允许字段缺失；所有已出现的值必须通过原有约束。
/// @since Beta v0.14.2
pub(super) fn optional_field(value: Option<&Value>, validate: impl FnOnce(&Value) -> bool) -> bool {
  value.is_none_or(validate)
}

/// 仅允许成对的游戏词条；其余字符按颜色规则检查，SQL 值由写入器参数绑定。
/// @since Beta v0.14.2
pub(super) fn marked_game_text(value: &Value, short_colors: bool) -> bool {
  let Some(text) = value.as_str().filter(|text| text.len() <= 16 * 1024) else {
    return false;
  };
  if !text.contains('{') {
    return game_color_text(value, short_colors);
  }
  let mut rest = text;
  let mut plain = String::with_capacity(text.len());
  let mut inside_link = false;
  while let Some(offset) = rest.find('{') {
    plain.push_str(&rest[..offset]);
    rest = &rest[offset..];
    if let Some(after_open) = rest.strip_prefix("{LINK#") {
      let Some((identifier, after_close)) = after_open.split_once('}') else { return false };
      if inside_link
        || identifier.is_empty()
        || identifier.len() > 32
        || !identifier.bytes().all(|byte| byte.is_ascii_alphanumeric())
      {
        return false;
      }
      inside_link = true;
      rest = after_close;
    } else if let Some(after_close) = rest.strip_prefix("{/LINK}") {
      if !inside_link {
        return false;
      }
      inside_link = false;
      rest = after_close;
    } else {
      plain.push('{');
      rest = &rest[1..];
    }
  }
  plain.push_str(rest);
  !inside_link && game_color_text(&Value::String(plain), short_colors)
}
