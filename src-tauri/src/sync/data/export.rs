//! 在同一读取事务内导出完整、有界的固定 v3 快照。
//! @since Beta v0.14.2

use super::TableKind;
use super::decode::DecodeBudget;
use super::normalize::normalize_export_record;
use super::schema::{SchemaUse, check_schema, decode_row, selection};
use super::snapshot::decode_records;
use super::{
  BusinessFingerprint, DATABASE, EMPTY, LIMIT, MAX_FIELD_BYTES, MAX_ROWS, MAX_SNAPSHOT_BYTES,
  MAX_SNAPSHOT_NODES, PreparedSnapshot, Records, SNAPSHOT_VERSION, TABLES,
};
use futures_util::TryStreamExt;
use serde_json::{Map, Value};
use sqlx::SqlitePool;

/// 使用同一读取事务导出四表；读取结束即释放事务，超出上限时不返回部分结果。
/// @since Beta v0.14.2
#[cfg(test)]
pub(super) async fn export_from_pool(pool: &SqlitePool) -> Result<String, String> {
  export_from_pool_with_limits(pool, MAX_SNAPSHOT_NODES, MAX_ROWS).await
}

/// 使用同一读取事务导出快照并构造本机业务指纹；生产发布用此入口复用已解析记录。
/// @since Beta v0.14.2
pub(super) async fn export_from_pool_prepared(
  pool: &SqlitePool,
) -> Result<PreparedSnapshot, String> {
  export_from_pool_prepared_with_limits(pool, MAX_SNAPSHOT_NODES, MAX_ROWS).await
}

/// 使用指定预算导出固定 v3 快照；仅测试调整预算，生产入口沿用完整上限。
/// @since Beta v0.14.2
#[cfg(test)]
pub(super) async fn export_from_pool_with_limits(
  pool: &SqlitePool,
  max_nodes: usize,
  max_rows: usize,
) -> Result<String, String> {
  export_records_from_pool_with_limits(pool, max_nodes, max_rows)
    .await
    .map(|(snapshot, _)| snapshot)
}

/// 使用指定预算导出快照并构造本机业务指纹；仅测试调整预算。
/// @since Beta v0.14.2
pub(super) async fn export_from_pool_prepared_with_limits(
  pool: &SqlitePool,
  max_nodes: usize,
  max_rows: usize,
) -> Result<PreparedSnapshot, String> {
  let (snapshot, records) = export_records_from_pool_with_limits(pool, max_nodes, max_rows).await?;
  let fingerprint = BusinessFingerprint::from_records(records)?;
  Ok(PreparedSnapshot { snapshot, fingerprint })
}

/// 在同一读取事务导出快照，并把业务校验后的四表记录交给调用方复用。
/// @since Beta v0.14.2
async fn export_records_from_pool_with_limits(
  pool: &SqlitePool,
  max_nodes: usize,
  max_rows: usize,
) -> Result<(String, Records), String> {
  let mut tx = pool.begin().await.map_err(|_| DATABASE.to_string())?;
  let mut tables = Map::new();
  let mut total_rows = 0usize;
  let mut bytes = 0usize;
  let mut budget = DecodeBudget::new(max_nodes.min(MAX_SNAPSHOT_NODES), max_rows.min(MAX_ROWS));
  budget.nodes = budget.nodes.checked_sub(3 + TABLES.len()).ok_or(LIMIT)?;
  for table in TABLES {
    let projection = check_schema(&mut tx, table, SchemaUse::Export).await?;
    let order = if table.kind == TableKind::GachaRecords { "\"id\"" } else { "\"uid\", \"id\"" };
    let sql = format!(
      "SELECT {} FROM main.\"{}\" ORDER BY {}",
      selection(table, &projection),
      table.name,
      order
    );
    // 投影、表名和排序均由白名单及固定分支生成，不包含记录值。
    let mut stream = sqlx::query(sqlx::AssertSqlSafe(sql)).fetch(&mut *tx);
    let mut records = Vec::new();
    while let Some(row) = stream.try_next().await.map_err(|_| DATABASE.to_string())? {
      total_rows += 1;
      budget.rows = budget.rows.checked_sub(1).ok_or(LIMIT)?;
      let mut record = decode_row(table, &row)?;
      normalize_export_record(table, &mut record)?;
      if record
        .values()
        .any(|value| value.as_str().is_some_and(|text| text.len() > MAX_FIELD_BYTES))
      {
        return Err(LIMIT.into());
      }
      budget.nodes = budget.nodes.checked_sub(1 + record.len()).ok_or(LIMIT)?;
      let value = Value::Object(record);
      bytes = bytes
        .checked_add(serde_json::to_vec(&value).map_err(|_| DATABASE.to_string())?.len() + 1)
        .ok_or_else(|| LIMIT.to_string())?;
      if bytes > MAX_SNAPSHOT_BYTES {
        return Err(LIMIT.into());
      }
      records.push(value);
    }
    drop(stream);
    tables.insert(table.name.into(), Value::Array(records));
  }
  if total_rows == 0 {
    return Err(EMPTY.into());
  }
  // 四表已在同一事务中读取完毕；后续编码和业务校验不再持有数据库连接。
  tx.commit().await.map_err(|_| DATABASE.to_string())?;
  let root = Value::Object(Map::from_iter([
    ("version".into(), Value::from(SNAPSHOT_VERSION)),
    ("tables".into(), Value::Object(tables)),
  ]));
  let serialized = serde_json::to_string(&root).map_err(|_| DATABASE.to_string())?;
  if serialized.len() > MAX_SNAPSHOT_BYTES {
    return Err(LIMIT.into());
  }
  // 直接消费已构造的值；外层节点和行预算已在构造时扣除，内嵌 JSON 仍由同一预算校验。
  let records = decode_records(root, &mut budget)?;
  Ok((serialized, records))
}
