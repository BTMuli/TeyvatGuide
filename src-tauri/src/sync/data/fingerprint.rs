//! 已校验同步记录的业务投影，仅用于单次发布去重。
//! @since Beta v0.14.2

use super::TableKind;
use super::conflict::same_snapshot_row;
use super::{COMPARISON_LIMIT, INVALID, MAX_IMPORT_COMPARISON_BYTES, Records, TABLES, Table};
use serde_json::{Map, Value};

/// 保留按业务主键排序的紧凑行，避免在导出本机记录期间长期持有远端 JSON 树。
/// @since Beta v0.14.2
pub(crate) struct BusinessFingerprint {
  tables: Vec<Vec<Box<[u8]>>>,
}

impl BusinessFingerprint {
  /// 解码阶段已经按表校验主键并排除重复，排序后即可按行比较。
  /// @since Beta v0.14.2
  pub(super) fn from_records(records: Records) -> Result<Self, String> {
    if records.len() != TABLES.len() {
      return Err(INVALID.into());
    }
    let mut tables = Vec::with_capacity(TABLES.len());
    let mut remaining = MAX_IMPORT_COMPARISON_BYTES;
    for (table, mut rows) in TABLES.iter().zip(records) {
      rows.sort_unstable_by(|a, b| row_key(table, a).cmp(&row_key(table, b)));
      let mut encoded = Vec::with_capacity(rows.len());
      for mut row in rows {
        row.remove("updated");
        let bytes = serde_json::to_vec(&row).map_err(|_| INVALID)?;
        remaining = remaining.checked_sub(bytes.len()).ok_or(COMPARISON_LIMIT)?;
        encoded.push(bytes.into_boxed_slice());
      }
      tables.push(encoded);
    }
    Ok(Self { tables })
  }

  /// 字节相同时直接命中。只有表示不同的行才按拉取时的字段与期次规则比较。
  /// @since Beta v0.14.2
  pub(crate) fn matches(&self, other: &Self) -> bool {
    TABLES.iter().zip(&self.tables).zip(&other.tables).all(|((table, left), right)| {
      left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| {
          if a == b {
            return true;
          }
          match (serde_json::from_slice(a), serde_json::from_slice(b)) {
            (Ok(left), Ok(right)) => same_snapshot_row(table, &left, &right),
            _ => false,
          }
        })
    })
  }
}

/// 祈愿使用全局文本 ID，高难记录使用 UID 和整数 ID。
/// @since Beta v0.14.2
fn row_key<'a>(table: &Table, row: &'a Map<String, Value>) -> (&'a str, i64) {
  if table.kind == TableKind::GachaRecords {
    (row["id"].as_str().unwrap(), 0)
  } else {
    (row["uid"].as_str().unwrap(), row["id"].as_i64().unwrap())
  }
}
