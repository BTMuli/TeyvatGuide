//! 已校验同步记录的保守业务指纹；仅用于本次进程内的快速去重比较。
//! @since Beta v0.14.2

use super::normalize::missing_wish_name;
use super::value::no_skipped_floor;
use super::{Kind, TABLES, Table};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

const CANONICAL_DOMAIN: &str = "TeyvatGuide/business-fingerprint/canonical";
const CANONICAL_VERSION: u8 = 1;
const ROW_DOMAIN: &str = "TeyvatGuide/business-fingerprint/row";
const ROW_VERSION: u8 = 1;
const TABLE_DOMAIN: &str = "TeyvatGuide/business-fingerprint/table";
const TABLE_VERSION: u8 = 1;
const TOTAL_DOMAIN: &str = "TeyvatGuide/business-fingerprint/total";
const TOTAL_VERSION: u8 = 1;

/// 业务投影的总摘要及其精确 canonical 字节流。
///
/// canonical 已包含完整的表、行和字段边界，因此 matches 不仅依赖摘要，
/// 也会逐字节核对投影，避免把 SHA-256 碰撞当作相同记录。
/// @since Beta v0.14.2
pub(crate) struct BusinessFingerprint {
  hash: [u8; 32],
  canonical: Vec<u8>,
}

impl BusinessFingerprint {
  /// 从已经完成快照校验的四表记录构造业务指纹。
  ///
  /// 行只按业务主键排序，字段值保持固定表定义顺序；不会重新执行记录校验，
  /// 也不会调用导出规范化或危战时间兼容逻辑。
  /// @since Beta v0.14.2
  pub(super) fn from_records(records: super::Records) -> Result<Self, String> {
    let mut tables = records.into_iter();
    let mut writer = CanonicalWriter::new();
    writer.write_u8(b'd')?;
    writer.write_string(CANONICAL_DOMAIN)?;
    writer.write_u8(CANONICAL_VERSION)?;
    writer.write_len(TABLES.len())?;
    let mut table_hashes = Vec::with_capacity(TABLES.len());

    for (table_index, table) in TABLES.iter().enumerate() {
      let rows = tables.next().ok_or_else(invalid_data)?;
      let row_count = rows.len();
      writer.write_u8(b't')?;
      writer.write_string(table.name)?;
      writer.write_len(row_count)?;

      let mut encoded_rows = Vec::with_capacity(rows.len());
      let mut pending_bytes = 0usize;
      for row in rows {
        let key = row_key(table, &row)?;
        let bytes = encode_row(table, &row)?;
        let row_size =
          bytes.len().checked_add(1 + std::mem::size_of::<u64>()).ok_or_else(comparison_limit)?;
        pending_bytes = pending_bytes.checked_add(row_size).ok_or_else(comparison_limit)?;
        writer.ensure_growth(pending_bytes)?;
        encoded_rows.push(EncodedRow { key, bytes });
      }
      encoded_rows
        .sort_by(|left, right| left.key.cmp(&right.key).then_with(|| left.bytes.cmp(&right.bytes)));

      let mut row_hashes = Vec::with_capacity(encoded_rows.len());
      for mut row in encoded_rows {
        row_hashes.push(row_hash(&row.bytes));
        writer.write_u8(b'r')?;
        writer.write_len(row.bytes.len())?;
        writer.append_vec(&mut row.bytes)?;
      }
      table_hashes.push((table_index, table.name, row_count, table_hash(table, &row_hashes)));
    }
    if tables.next().is_some() {
      return Err(invalid_data());
    }

    let canonical = writer.into_bytes();
    let hash = total_hash(&table_hashes);
    Ok(Self { hash, canonical })
  }

  /// 先比较总摘要，再逐字节比较同一业务投影。
  /// @since Beta v0.14.2
  pub(crate) fn matches(&self, other: &Self) -> bool {
    self.hash == other.hash && self.canonical == other.canonical
  }
}

/// 已排序行的业务主键。
/// @since Beta v0.14.2
#[derive(Ord, PartialOrd, Eq, PartialEq)]
enum RowKey {
  Wish(String),
  Record(String, i64),
}

/// 暂存一行的排序键和 canonical 字节，随后移动进总字节流。
/// @since Beta v0.14.2
struct EncodedRow {
  key: RowKey,
  bytes: Vec<u8>,
}

/// 读取行排序所需的已校验主键。
/// @since Beta v0.14.2
fn row_key(table: &Table, row: &Map<String, Value>) -> Result<RowKey, String> {
  if table.name == "GachaRecords" {
    let id = row.get("id").and_then(Value::as_str).ok_or_else(invalid_data)?;
    return Ok(RowKey::Wish(id.to_owned()));
  }
  let uid = row.get("uid").and_then(Value::as_str).ok_or_else(invalid_data)?;
  let id = row.get("id").and_then(Value::as_i64).ok_or_else(invalid_data)?;
  Ok(RowKey::Record(uid.to_owned(), id))
}

/// 按固定列顺序编码一行，并排除仅表示本地写入时间的 updated。
/// @since Beta v0.14.2
fn encode_row(table: &Table, row: &Map<String, Value>) -> Result<Vec<u8>, String> {
  let mut writer = CanonicalWriter::new();
  writer.write_u8(b'R')?;
  writer.write_len(table.columns.iter().filter(|column| column.name != "updated").count())?;
  for column in table.columns.iter().filter(|column| column.name != "updated") {
    let value = row.get(column.name).ok_or_else(invalid_data)?;
    writer.write_u8(b'c')?;
    writer.write_string(column.name)?;
    writer.write_u8(kind_tag(column.kind))?;
    encode_field(&mut writer, table, column.name, column.kind, value)?;
  }
  Ok(writer.into_bytes())
}

/// 编码字段并应用唯一允许的业务等价项。
/// @since Beta v0.14.2
fn encode_field(
  writer: &mut CanonicalWriter,
  table: &Table,
  column: &str,
  kind: Kind,
  value: &Value,
) -> Result<(), String> {
  if table.name == "GachaRecords" && column == "name" && missing_wish_name(value) {
    return writer.write_string("");
  }
  if table.name == "SpiralAbyss" && column == "skippedFloor" && no_skipped_floor(value) {
    return writer.write_u8(b'n');
  }
  if kind == Kind::Json {
    let text = value.as_str().ok_or_else(invalid_data)?;
    let mut nested = serde_json::from_str::<Value>(text).map_err(|_| invalid_data())?;
    if table.name == "RoleCombat" && column == "detail" {
      if let Some(detail) = nested.as_object_mut() {
        detail.remove("lineup_link");
      }
    }
    return encode_json_value(writer, &nested);
  }
  encode_json_value(writer, value)
}

/// 为固定字段类型写入一个独立的类型标记。
/// @since Beta v0.14.2
fn kind_tag(kind: Kind) -> u8 {
  match kind {
    Kind::Text => 1,
    Kind::Json => 2,
    Kind::Integer => 3,
    Kind::Boolean => 4,
  }
}

/// 递归编码 JSON；对象键排序，数组顺序和数字类型保持不变。
/// @since Beta v0.14.2
fn encode_json_value(writer: &mut CanonicalWriter, value: &Value) -> Result<(), String> {
  match value {
    Value::Null => writer.write_u8(b'n'),
    Value::Bool(value) => writer.write_u8(if *value { b'b' } else { b'f' }),
    Value::Number(number) => {
      if let Some(value) = number.as_i64() {
        writer.write_u8(b'i')?;
        writer.write_i64(value)
      } else if let Some(value) = number.as_u64() {
        writer.write_u8(b'u')?;
        writer.write_u64(value)
      } else {
        writer.write_u8(b'd')?;
        writer.write_string(&number.to_string())
      }
    }
    Value::String(value) => writer.write_string(value),
    Value::Array(values) => {
      writer.write_u8(b'a')?;
      writer.write_len(values.len())?;
      for value in values {
        encode_json_value(writer, value)?;
      }
      Ok(())
    }
    Value::Object(fields) => {
      let mut entries: Vec<_> = fields.iter().collect();
      entries.sort_unstable_by(|left, right| left.0.cmp(right.0));
      writer.write_u8(b'o')?;
      writer.write_len(entries.len())?;
      for (key, value) in entries {
        writer.write_string(key)?;
        encode_json_value(writer, value)?;
      }
      Ok(())
    }
  }
}

/// 对一行 canonical 字节计算带独立 domain/version 和长度边界的摘要。
/// @since Beta v0.14.2
fn row_hash(row: &[u8]) -> [u8; 32] {
  let mut digest = Sha256::new();
  update_hash_domain(&mut digest, ROW_DOMAIN, ROW_VERSION);
  update_hash_len(&mut digest, row.len());
  digest.update(row);
  digest.finalize().into()
}

/// 聚合固定表名、行数及已排序行摘要，得到单表摘要。
/// @since Beta v0.14.2
fn table_hash(table: &Table, row_hashes: &[[u8; 32]]) -> [u8; 32] {
  let mut digest = Sha256::new();
  update_hash_domain(&mut digest, TABLE_DOMAIN, TABLE_VERSION);
  update_hash_string(&mut digest, table.name);
  update_hash_len(&mut digest, row_hashes.len());
  for row_hash in row_hashes {
    digest.update(row_hash);
  }
  digest.finalize().into()
}

/// 按 TABLES 固定顺序聚合表名、行数和单表摘要，得到总业务摘要。
/// @since Beta v0.14.2
fn total_hash(table_hashes: &[(usize, &str, usize, [u8; 32])]) -> [u8; 32] {
  let mut digest = Sha256::new();
  update_hash_domain(&mut digest, TOTAL_DOMAIN, TOTAL_VERSION);
  update_hash_len(&mut digest, table_hashes.len());
  for (table_index, table_name, row_count, table_hash) in table_hashes {
    update_hash_len(&mut digest, *table_index);
    update_hash_string(&mut digest, table_name);
    update_hash_len(&mut digest, *row_count);
    digest.update(table_hash);
  }
  digest.finalize().into()
}

/// 追加 hash 层级的 domain、长度和版本边界。
/// @since Beta v0.14.2
fn update_hash_domain(digest: &mut Sha256, domain: &str, version: u8) {
  update_hash_string(digest, domain);
  digest.update([version]);
}

/// 追加 hash 层级的固定宽度长度。
/// @since Beta v0.14.2
fn update_hash_len(digest: &mut Sha256, length: usize) {
  digest.update((length as u64).to_be_bytes());
}

/// 追加 hash 层级的 UTF-8 字符串及长度。
/// @since Beta v0.14.2
fn update_hash_string(digest: &mut Sha256, value: &str) {
  update_hash_len(digest, value.len());
  digest.update(value.as_bytes());
}

/// 以表定义中的类型值表示业务错误，避免泄露输入内容。
/// @since Beta v0.14.2
fn invalid_data() -> String {
  super::INVALID.to_owned()
}

/// 返回现有比较字节预算错误。
/// @since Beta v0.14.2
fn comparison_limit() -> String {
  super::COMPARISON_LIMIT.to_owned()
}

/// 受 MAX_IMPORT_COMPARISON_BYTES 限制的 canonical 字节写入器。
/// @since Beta v0.14.2
struct CanonicalWriter {
  bytes: Vec<u8>,
}

impl CanonicalWriter {
  /// 创建空的 canonical 字节流。
  /// @since Beta v0.14.2
  fn new() -> Self {
    Self { bytes: Vec::new() }
  }

  /// 取出已经构造的 canonical 字节流。
  /// @since Beta v0.14.2
  fn into_bytes(self) -> Vec<u8> {
    self.bytes
  }

  /// 检查追加后不会超过现有导入比对预算。
  /// @since Beta v0.14.2
  fn ensure_growth(&self, additional: usize) -> Result<(), String> {
    self
      .bytes
      .len()
      .checked_add(additional)
      .filter(|length| *length <= super::MAX_IMPORT_COMPARISON_BYTES)
      .map(|_| ())
      .ok_or_else(comparison_limit)
  }

  /// 追加借用字节并应用总预算。
  /// @since Beta v0.14.2
  fn append_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
    self.ensure_growth(bytes.len())?;
    self.bytes.extend_from_slice(bytes);
    Ok(())
  }

  /// 移动一段已经编码的行字节，避免保留第二份值树。
  /// @since Beta v0.14.2
  fn append_vec(&mut self, bytes: &mut Vec<u8>) -> Result<(), String> {
    self.ensure_growth(bytes.len())?;
    self.bytes.append(bytes);
    Ok(())
  }

  /// 追加一个单字节类型或边界标记。
  /// @since Beta v0.14.2
  fn write_u8(&mut self, value: u8) -> Result<(), String> {
    self.append_bytes(&[value])
  }

  /// 追加大端整数，避免平台字节序影响 canonical。
  /// @since Beta v0.14.2
  fn write_u64(&mut self, value: u64) -> Result<(), String> {
    self.append_bytes(&value.to_be_bytes())
  }

  /// 追加有符号整数的精确二进制表示。
  /// @since Beta v0.14.2
  fn write_i64(&mut self, value: i64) -> Result<(), String> {
    self.append_bytes(&value.to_be_bytes())
  }

  /// 追加固定宽度长度边界。
  /// @since Beta v0.14.2
  fn write_len(&mut self, length: usize) -> Result<(), String> {
    let length = u64::try_from(length).map_err(|_| invalid_data())?;
    self.write_u64(length)
  }

  /// 追加带类型和长度边界的 UTF-8 字符串。
  /// @since Beta v0.14.2
  fn write_string(&mut self, value: &str) -> Result<(), String> {
    self.write_u8(b's')?;
    self.write_len(value.len())?;
    self.append_bytes(value.as_bytes())
  }
}
