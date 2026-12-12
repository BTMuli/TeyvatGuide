//! 严格 JSON 解码及共享节点、行和字段预算。
//! @since Beta v0.14.2

use super::{
  INVALID, LIMIT, MAX_FIELD_BYTES, MAX_ROWS, MAX_SNAPSHOT_NODES, SNAPSHOT_VERSION, TABLES, Table,
  VERSION_UNSUPPORTED,
};
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::fmt;

/// 解码前逐项扣除的节点和行预算；只向调用方返回固定错误。
/// @since Beta v0.14.2
pub(super) struct DecodeBudget {
  pub(super) nodes: usize,
  pub(super) rows: usize,
  rejection: Option<&'static str>,
}

impl DecodeBudget {
  /// 为整包或单个本机 JSON 字段创建预算。
  /// @since Beta v0.14.2
  pub(super) fn new(nodes: usize, rows: usize) -> Self {
    Self { nodes, rows, rejection: None }
  }

  /// 记下明确的拒绝类别，不使用可能含输入的 Serde 诊断。
  /// @since Beta v0.14.2
  fn reject<E: de::Error>(&mut self, reason: &'static str) -> E {
    self.rejection = Some(reason);
    E::custom(reason)
  }
}

/// 快照外层只接受已知的表、列和标量；内嵌 JSON 另由业务校验器验证。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
pub(super) enum JsonShape {
  Snapshot,
  Tables,
  Rows(&'static Table),
  Row(&'static Table),
  Scalar,
  Nested,
}

impl JsonShape {
  /// 在读取值之前确认对象键有对应的已知结构。
  /// @since Beta v0.14.2
  fn field(self, key: &str) -> Option<Self> {
    match (self, key) {
      (Self::Snapshot, "version") => Some(Self::Scalar),
      (Self::Snapshot, "tables") => Some(Self::Tables),
      (Self::Tables, _) => TABLES.iter().find(|table| table.name == key).map(Self::Rows),
      (Self::Row(table), _) if table.columns.iter().any(|column| column.name == key) => {
        Some(Self::Scalar)
      }
      (Self::Nested, _) => Some(Self::Nested),
      _ => None,
    }
  }
}

/// 严格 JSON 解码器，所有子值使用同一预算并拒绝重复键。
/// @since Beta v0.14.2
struct StrictDecoder<'a> {
  budget: &'a mut DecodeBudget,
  shape: JsonShape,
}

impl<'de> DeserializeSeed<'de> for StrictDecoder<'_> {
  type Value = Value;

  /// 新值或新记录尚未构造时先扣除相应预算。
  /// @since Beta v0.14.2
  fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
    if self.budget.nodes == 0 {
      return Err(self.budget.reject(LIMIT));
    }
    self.budget.nodes -= 1;
    if matches!(self.shape, JsonShape::Row(_)) {
      if self.budget.rows == 0 {
        return Err(self.budget.reject(LIMIT));
      }
      self.budget.rows -= 1;
    }
    match self.shape {
      JsonShape::Snapshot | JsonShape::Tables | JsonShape::Row(_) => {
        deserializer.deserialize_map(self)
      }
      JsonShape::Rows(_) => deserializer.deserialize_seq(self),
      JsonShape::Scalar | JsonShape::Nested => deserializer.deserialize_any(self),
    }
  }
}

impl<'de> Visitor<'de> for StrictDecoder<'_> {
  type Value = Value;

  /// 描述解析器期望的值。
  /// @since Beta v0.14.2
  fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
    formatter.write_str("a supported sync JSON value")
  }

  /// 接收空值。
  /// @since Beta v0.14.2
  fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
    Ok(Value::Null)
  }

  /// 接收布尔值。
  /// @since Beta v0.14.2
  fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
    Ok(Value::Bool(value))
  }

  /// 接收有符号整数。
  /// @since Beta v0.14.2
  fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
    Ok(Value::Number(value.into()))
  }

  /// 接收无符号整数。
  /// @since Beta v0.14.2
  fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
    Ok(Value::Number(value.into()))
  }

  /// 接收有限浮点数；字段校验另行限制数值范围。
  /// @since Beta v0.14.2
  fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
    Number::from_f64(value).map(Value::Number).ok_or_else(|| E::custom("invalid number"))
  }

  /// 在复制表列文本之前限制长度。
  /// @since Beta v0.14.2
  fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
    if matches!(self.shape, JsonShape::Scalar) && value.len() > MAX_FIELD_BYTES {
      return Err(self.budget.reject(LIMIT));
    }
    Ok(Value::String(value.to_owned()))
  }

  /// 只接受表行数组或内嵌数组，不解析标量位置上的子值。
  /// @since Beta v0.14.2
  fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
    let shape = match self.shape {
      JsonShape::Rows(table) => JsonShape::Row(table),
      JsonShape::Nested => JsonShape::Nested,
      _ => return Err(de::Error::custom("unexpected array")),
    };
    let mut values = Vec::new();
    while let Some(value) = seq.next_element_seed(StrictDecoder { budget: self.budget, shape })? {
      if values.len() >= MAX_ROWS {
        return Err(self.budget.reject(LIMIT));
      }
      values.push(value);
    }
    Ok(Value::Array(values))
  }

  /// 未知或重复的键在读取其值之前失败。
  /// @since Beta v0.14.2
  fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
    if matches!(self.shape, JsonShape::Scalar) {
      return Err(de::Error::custom("unexpected object"));
    }
    let mut values = Map::new();
    while let Some(key) = map.next_key::<String>()? {
      if values.len() >= 1024 {
        return Err(self.budget.reject(LIMIT));
      }
      let shape = self.shape.field(&key).ok_or_else(|| de::Error::custom("unknown key"))?;
      if values.contains_key(&key) {
        return Err(de::Error::custom("duplicate key"));
      }
      let value = map.next_value_seed(StrictDecoder { budget: self.budget, shape })?;
      if matches!(self.shape, JsonShape::Snapshot) && key == "version" {
        match value.as_u64() {
          Some(SNAPSHOT_VERSION) => {}
          Some(version) if version > 0 => return Err(self.budget.reject(VERSION_UNSUPPORTED)),
          _ => return Err(de::Error::custom("invalid sync version")),
        }
      }
      values.insert(key, value);
    }
    Ok(Value::Object(values))
  }
}

/// 解析一个本机 JSON 字段，保留现有的字节、重复键和容器约束。
/// @since Beta v0.14.2
pub(super) fn parse_json(input: &str, limit: usize) -> Result<Value, String> {
  parse_bounded_json(input, limit, JsonShape::Nested, &mut DecodeBudget::new(MAX_SNAPSHOT_NODES, 0))
}

/// 在分配 JSON 树的过程中应用预算；Serde 自带的嵌套深度限制仍然启用。
/// @since Beta v0.14.2
pub(super) fn parse_bounded_json(
  input: &str,
  limit: usize,
  shape: JsonShape,
  budget: &mut DecodeBudget,
) -> Result<Value, String> {
  if input.len() > limit {
    return Err(LIMIT.into());
  }
  let mut deserializer = serde_json::Deserializer::from_str(input);
  StrictDecoder { budget, shape }
    .deserialize(&mut deserializer)
    .and_then(|value| deserializer.end().map(|_| value))
    .map_err(|_| budget.rejection.unwrap_or(INVALID).into())
}

/// 解析存放在 SQLite TEXT 列中的 JSON；不改写存储文本。
/// @since Beta v0.14.2
pub(super) fn parse_nested(value: &Value) -> Option<Value> {
  value.as_str().and_then(|s| parse_json(s, MAX_FIELD_BYTES).ok())
}
