//! 幽境危战固定字段规则、兼容投影与安全诊断。
//! @since Beta v0.14.2

use super::value::{marked_game_text, number, safe_image, safe_text};
use super::{MAX_ARRAY, MAX_CHALLENGE_SECONDS, MAX_SAFE_INTEGER};
use serde_json::Value;
use std::fmt;

/// 危战对象使用固定的同步形状和数值规则。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
pub(super) enum ChallengeObject {
  Mode,
  Best,
  Encounter,
  Team,
  Avatar,
  Monster,
  Tag,
  Bling,
}

/// 危战字段值格式；数组上限、文本和图片沿用同步边界。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
pub(super) enum ChallengeRule {
  Integer(i64),
  ElapsedSeconds,
  Text,
  LegacyNumericText,
  Image,
  OptionalNullableImage,
  Boolean,
  Object(ChallengeObject),
  OptionalNullableObject(ChallengeObject),
  Objects(ChallengeObject),
  Texts,
}

/// 可对外显示的固定理由。只有协议上下限可作为数字输出，不能含原始值。
/// @since Beta v0.14.2
pub(super) enum ChallengeReason {
  Missing,
  Extra,
  Object,
  Array,
  ArrayLimit,
  Integer(i64),
  ElapsedSeconds,
  String,
  TextPolicy,
  ImagePolicy,
  Boolean,
}

impl fmt::Display for ChallengeReason {
  /// 只渲染协议约束，不格式化不可信输入。
  /// @since Beta v0.14.2
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Missing => f.write_str("缺少必要字段"),
      Self::Extra => f.write_str("含未知字段，未显示其名称"),
      Self::Object => f.write_str("须为对象"),
      Self::Array => f.write_str("须为数组"),
      Self::ArrayLimit => write!(f, "数组超过 {MAX_ARRAY} 项上限"),
      Self::Integer(max) => write!(f, "须为 0 到 {max} 的整数"),
      Self::ElapsedSeconds => write!(f, "须为 0 到 {MAX_CHALLENGE_SECONDS} 的有限秒数"),
      Self::String => f.write_str("须为文本"),
      Self::TextPolicy => f.write_str("文本标记、字符或长度不受支持"),
      Self::ImagePolicy => f.write_str("图片路径不符合同步白名单"),
      Self::Boolean => f.write_str("须为布尔值"),
    }
  }
}

/// 只携带固定路径、固定理由和值类别；不存储记录内容、实际索引或未知键。
/// @since Beta v0.14.2
pub(super) struct ChallengeIssue {
  pub(super) path: String,
  pub(super) reason: ChallengeReason,
  pub(super) observed: &'static str,
}

impl ChallengeIssue {
  /// 把原始值仅映射为安全类型标签。
  /// @since Beta v0.14.2
  pub(super) fn at_value(reason: ChallengeReason, value: &Value) -> Self {
    let observed = match value {
      Value::Null => "空值",
      Value::Bool(_) => "布尔值",
      Value::Number(_) => "数字",
      Value::String(_) => "文本",
      Value::Array(_) => "数组",
      Value::Object(_) => "对象",
    };
    Self { path: String::new(), reason, observed }
  }

  /// 追加由协议声明给出的父字段，不接受动态键。
  /// @since Beta v0.14.2
  fn in_field(mut self, field: &'static str) -> Self {
    self.path.insert_str(0, field);
    self.path.insert(0, '.');
    self
  }

  /// 数组只显示类别，不返回失败记录的位置。
  /// @since Beta v0.14.2
  fn in_item(mut self) -> Self {
    self.path.insert_str(0, "[]");
    self
  }
}

/// 只接受原范围内的有限数字，不改变秒数或单位。
/// @since Beta v0.14.2
fn challenge_elapsed_seconds(value: &Value) -> Option<f64> {
  value.as_f64().filter(|second| (0.0..=MAX_CHALLENGE_SECONDS as f64).contains(second))
}

impl ChallengeObject {
  /// 危战对象字段和规则只在此声明一次，保持既有取值范围。
  /// @since Beta v0.14.2
  fn fields(self) -> &'static [(&'static str, ChallengeRule)] {
    use ChallengeRule::{
      Boolean, ElapsedSeconds, Image, Integer, LegacyNumericText, Object, Objects,
      OptionalNullableImage, OptionalNullableObject, Text, Texts,
    };
    match self {
      Self::Mode => &[
        ("best", OptionalNullableObject(Self::Best)),
        ("challenge", Objects(Self::Encounter)),
        ("has_data", Boolean),
      ],
      Self::Best => &[("difficulty", Integer(6)), ("second", ElapsedSeconds), ("icon", Image)],
      Self::Encounter => &[
        ("name", Text),
        ("second", ElapsedSeconds),
        ("teams", Objects(Self::Team)),
        ("best_avatar", Objects(Self::Avatar)),
        ("monster", Object(Self::Monster)),
      ],
      Self::Team => &[
        ("avatar_id", Integer(1_000_000_000)),
        ("name", Text),
        ("element", Text),
        ("image", Image),
        ("level", Integer(1_000)),
        ("rarity", Integer(5)),
        ("rank", Integer(6)),
      ],
      Self::Avatar => &[
        ("avatar_id", Integer(1_000_000_000)),
        ("side_icon", Image),
        ("dps", LegacyNumericText),
        ("type", Integer(2)),
      ],
      Self::Monster => &[
        ("name", Text),
        ("level", Integer(1_000)),
        ("icon", Image),
        ("desc", Texts),
        ("tags", Objects(Self::Tag)),
        ("monster_id", Integer(1_000_000_000)),
      ],
      Self::Tag => &[("type", LegacyNumericText), ("desc", Text)],
      Self::Bling => &[
        ("avatar_id", Integer(1_000_000_000)),
        ("name", Text),
        ("element", Text),
        ("image", Image),
        ("side_icon", OptionalNullableImage),
        ("rarity", Integer(5)),
        ("is_plus", Boolean),
      ],
    }
  }

  /// 只在本机副本中投影已知同步字段及等价编码，保留业务值和数组顺序。
  /// @since Beta v0.14.2
  pub(super) fn project(self, value: &mut Value) -> bool {
    let Some(object) = value.as_object_mut() else { return false };
    let fields = self.fields();
    let before = object.len();
    object.retain(|field, _| fields.iter().any(|(known, _)| *known == field.as_str()));
    let mut changed = object.len() != before;
    for &(field, rule) in fields {
      changed |= object.get_mut(field).is_some_and(|value| rule.project(value));
    }
    changed
  }

  /// 严格验证对象并返回首个失败；未知字段名不会被用作报错路径。
  /// @since Beta v0.14.2
  pub(super) fn validate(self, value: &Value) -> Result<(), ChallengeIssue> {
    let object =
      value.as_object().ok_or_else(|| ChallengeIssue::at_value(ChallengeReason::Object, value))?;
    let fields = self.fields();
    let mut present = 0;
    for &(field, rule) in fields {
      let Some(item) = object.get(field) else {
        if matches!(
          rule,
          ChallengeRule::OptionalNullableObject(_) | ChallengeRule::OptionalNullableImage
        ) {
          continue;
        }
        return Err(
          ChallengeIssue {
            path: String::new(),
            reason: ChallengeReason::Missing,
            observed: "缺失",
          }
          .in_field(field),
        );
      };
      rule.validate(item).map_err(|issue| issue.in_field(field))?;
      present += 1;
    }
    if present != object.len() {
      return Err(ChallengeIssue::at_value(ChallengeReason::Extra, value));
    }
    Ok(())
  }
}

impl ChallengeRule {
  /// 按同一个字段规则投影已知子对象，保持数组长度和顺序。
  /// @since Beta v0.14.2
  pub(super) fn project(self, value: &mut Value) -> bool {
    match self {
      Self::Object(shape) | Self::OptionalNullableObject(shape) => shape.project(value),
      Self::Objects(shape) => value.as_array_mut().is_some_and(|items| {
        let mut changed = false;
        for item in items {
          changed |= shape.project(item);
        }
        changed
      }),
      Self::LegacyNumericText => {
        let Value::Number(number) = value else { return false };
        // 旧 DPS 和怪物标签按客户端语义把 1.0、-0.0 写成 1、0，其他数字按原精度序列化。
        let text = match number.as_f64() {
          Some(n) if n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER as f64 => {
            (n as i64).to_string()
          }
          _ => number.to_string(),
        };
        *value = Value::String(text);
        true
      }
      _ => false,
    }
  }

  /// 校验数组边界并用协议路径标记失败元素，不回传内容或序号。
  /// @since Beta v0.14.2
  fn validate_array(
    value: &Value,
    validate_item: impl Fn(&Value) -> Result<(), ChallengeIssue>,
  ) -> Result<(), ChallengeIssue> {
    let items =
      value.as_array().ok_or_else(|| ChallengeIssue::at_value(ChallengeReason::Array, value))?;
    if items.len() > MAX_ARRAY {
      return Err(ChallengeIssue::at_value(ChallengeReason::ArrayLimit, value));
    }
    for item in items {
      validate_item(item).map_err(ChallengeIssue::in_item)?;
    }
    Ok(())
  }

  /// 保留有限秒数规则，并允许安全的游戏词条和短颜色文本。
  /// @since Beta v0.14.2
  pub(super) fn validate(self, value: &Value) -> Result<(), ChallengeIssue> {
    use ChallengeReason as Reason;
    let reason = match self {
      Self::Integer(max) if !number(value, max) => Reason::Integer(max),
      Self::ElapsedSeconds if challenge_elapsed_seconds(value).is_none() => Reason::ElapsedSeconds,
      Self::Text | Self::LegacyNumericText | Self::Image if !value.is_string() => Reason::String,
      Self::Text | Self::LegacyNumericText if !safe_text(value) => Reason::TextPolicy,
      Self::Image if !safe_image(value) => Reason::ImagePolicy,
      Self::Boolean if !value.is_boolean() => Reason::Boolean,
      Self::OptionalNullableObject(_) | Self::OptionalNullableImage if value.is_null() => {
        return Ok(());
      }
      Self::OptionalNullableImage => return Self::Image.validate(value),
      Self::Object(shape) | Self::OptionalNullableObject(shape) => return shape.validate(value),
      Self::Objects(shape) => {
        return Self::validate_array(value, |item| shape.validate(item));
      }
      Self::Texts => {
        return Self::validate_array(value, |item| {
          if !item.is_string() {
            Self::Text.validate(item)
          } else if marked_game_text(item, true) {
            Ok(())
          } else {
            Err(ChallengeIssue::at_value(Reason::TextPolicy, item))
          }
        });
      }
      _ => return Ok(()),
    };
    Err(ChallengeIssue::at_value(reason, value))
  }
}
