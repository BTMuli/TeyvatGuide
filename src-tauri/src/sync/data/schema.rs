//! 同步白名单的 SQLite 表结构投影与有界行读取。
//! @since Beta v0.14.2

use super::TableKind;
use super::normalize::wish_missing_text;
use super::value::no_skipped_floor;
use super::{DATABASE, Kind, LIMIT, MAX_FIELD_BYTES, SCHEMA, Table};
use serde_json::{Map, Value};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::HashSet;

/// 源库只读取白名单字段；仅补缺路径要求未同步的目标列能提供默认值。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
pub(super) enum SchemaUse {
  Export,
  Import,
  Adopt,
}

/// 同一读取或写入事务内生效的、由固定协议列构成的 SQLite 投影。
/// @since Beta v0.14.2
pub(super) struct SchemaProjection {
  pub(super) missing: Vec<&'static str>,
  pub(super) required: Vec<&'static str>,
}

/// 只显示编译期已知的表、字段和原因，不输出实际列名、DDL 或记录。
/// @since Beta v0.14.2
fn schema_problem(table: &Table, field: Option<&'static str>, reason: &'static str) -> String {
  let location =
    field.map_or_else(|| table.name.to_owned(), |name| format!("{}.{name}", table.name));
  format!("SYNC_SCHEMA：{location}（{reason}）；请更新应用和数据库后重试；未更改数据库")
}

/// 按名称将物理表投影到固定同步字段；新增普通字段不加入协议，未知结构仍失败关闭。
/// @since Beta v0.14.2
pub(super) async fn check_schema(
  tx: &mut Transaction<'_, Sqlite>,
  table: &Table,
  usage: SchemaUse,
) -> Result<SchemaProjection, String> {
  // 使用带主库限定的 PRAGMA，不让同名普通表或临时对象遮蔽 table-list 查询。
  // SQL 标识符仅取自编译期 TABLES 白名单，不拼接快照或数据库返回的字段。
  let table_info = format!("PRAGMA main.table_list(\"{}\")", table.name);
  let info: Option<(String, String, String)> = sqlx::query_as(sqlx::AssertSqlSafe(table_info))
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| SCHEMA.to_string())?;
  if !matches!(info, Some((schema, name, kind)) if schema == "main" && name == table.name && kind == "table")
  {
    return Err(schema_problem(table, None, "缺少普通数据表"));
  }
  let pragma = format!("PRAGMA main.table_xinfo(\"{}\")", table.name);
  let columns = sqlx::query(sqlx::AssertSqlSafe(pragma))
    .fetch_all(&mut **tx)
    .await
    .map_err(|_| SCHEMA.to_string())?;
  let mut seen = HashSet::new();
  let mut required = Vec::new();
  let mut has_extra = false;
  for actual in &columns {
    let name: String = actual.try_get("name").map_err(|_| SCHEMA.to_string())?;
    let pk: i64 = actual.try_get("pk").map_err(|_| SCHEMA.to_string())?;
    let hidden: i64 = actual.try_get("hidden").map_err(|_| SCHEMA.to_string())?;
    let not_null = actual.try_get::<i64, _>("notnull").map_err(|_| SCHEMA.to_string())? != 0;
    let Some(expected) =
      table.columns.iter().find(|column| column.name.eq_ignore_ascii_case(&name))
    else {
      has_extra = true;
      if pk != 0 || hidden != 0 {
        return Err(schema_problem(table, None, "新增列参与主键或不是普通字段"));
      }
      if matches!(usage, SchemaUse::Import) && not_null {
        let default: Option<String> =
          actual.try_get("dflt_value").map_err(|_| SCHEMA.to_string())?;
        if default.as_deref().is_none_or(|value| {
          value
            .trim_matches(|c: char| c.is_ascii_whitespace() || matches!(c, '(' | ')'))
            .eq_ignore_ascii_case("NULL")
        }) {
          return Err(schema_problem(table, None, "新增必填字段没有可用的默认值"));
        }
      }
      continue;
    };
    let declared: String = actual.try_get("type").map_err(|_| SCHEMA.to_string())?;
    let expected_type = match expected.kind {
      Kind::Text | Kind::Json => "TEXT",
      Kind::Integer => "INTEGER",
      Kind::Boolean => "BOOLEAN",
    };
    if !seen.insert(expected.name)
      || !declared.eq_ignore_ascii_case(expected_type)
      || pk != expected.pk
      || hidden != 0
    {
      return Err(schema_problem(table, Some(expected.name), "字段类型、主键或存储方式不兼容"));
    }
    if !matches!(usage, SchemaUse::Export) && expected.nullable && not_null {
      required.push(expected.name);
    }
  }
  let missing: Vec<_> =
    table.columns.iter().map(|c| c.name).filter(|c| !seen.contains(c)).collect();
  // 1794df2b 引入可选 skippedFloor。只匹配完整的历史布局，不能把未知重命名误当成列缺失。
  let legacy_abyss =
    !has_extra && table.kind == TableKind::SpiralAbyss && missing == ["skippedFloor"];
  if !missing.is_empty() && !legacy_abyss {
    return Err(schema_problem(table, missing.first().copied(), "缺少受支持的字段"));
  }
  // 只读导出不会触发写入副作用；补缺和采用仍需排除触发器及外键。
  if matches!(usage, SchemaUse::Export) {
    return Ok(SchemaProjection { missing, required });
  }
  let triggers: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM main.sqlite_master WHERE type = 'trigger' AND tbl_name = $1 COLLATE NOCASE) + (SELECT count(*) FROM temp.sqlite_master WHERE type = 'trigger' AND tbl_name = $1 COLLATE NOCASE)")
    .bind(table.name).fetch_one(&mut **tx).await.map_err(|_| SCHEMA.to_string())?;
  if triggers != 0 {
    return Err(schema_problem(table, None, "存在不受支持的触发器"));
  }
  let fk = format!("PRAGMA main.foreign_key_list(\"{}\")", table.name);
  if sqlx::query(sqlx::AssertSqlSafe(fk))
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| SCHEMA.to_string())?
    .is_some()
  {
    return Err(schema_problem(table, None, "存在不受支持的外键约束"));
  }
  Ok(SchemaProjection { missing, required })
}

/// 写入前检查所有行都能无损存储；仅允许旧深渊省略无值的跳层字段。
/// @since Beta v0.14.2
pub(super) fn check_projection_rows(
  table: &Table,
  projection: &SchemaProjection,
  rows: &[Map<String, Value>],
) -> Result<(), String> {
  for &field in &projection.missing {
    if rows.iter().any(|row| {
      let value = &row[field];
      !(value.is_null() || (field == "skippedFloor" && no_skipped_floor(value)))
    }) {
      return Err(schema_problem(table, Some(field), "旧表没有位置保存快照中的字段值"));
    }
  }
  for &field in &projection.required {
    if wish_missing_text(table, field).is_none() && rows.iter().any(|row| row[field].is_null()) {
      return Err(schema_problem(table, Some(field), "目标字段不允许空值"));
    }
  }
  Ok(())
}

/// 在 SQLite 内截住超限值；不把它读进 Rust，也不误当 SQL NULL。
/// @since Beta v0.14.2
pub(super) fn selection(table: &Table, projection: &SchemaProjection) -> String {
  table
    .columns
    .iter()
    .map(|c| {
      if projection.missing.contains(&c.name) {
        return "NULL, 'null'".to_owned();
      }
      let column = format!("\"{}\"", c.name);
      let too_large = format!("length(CAST({column} AS BLOB)) > {MAX_FIELD_BYTES}");
      format!(
        "CASE WHEN {too_large} THEN NULL ELSE {column} END, \
         CASE WHEN {too_large} THEN 'sync_field_limit' ELSE typeof({column}) END"
      )
    })
    .collect::<Vec<_>>()
    .join(", ")
}

/// 无损读取有限大小的一行，仅接受 NULL、文本和预期的整数存储类型。
/// @since Beta v0.14.2
pub(super) fn decode_row(
  table: &Table,
  row: &sqlx::sqlite::SqliteRow,
) -> Result<Map<String, Value>, String> {
  let mut result = Map::new();
  for (index, column) in table.columns.iter().enumerate() {
    let actual: String = row.try_get(index * 2 + 1).map_err(|_| DATABASE.to_string())?;
    let value = match (actual.as_str(), column.kind) {
      ("sync_field_limit", _) => return Err(LIMIT.into()),
      ("null", _) => Value::Null,
      ("text", Kind::Text | Kind::Json) => {
        let value: String = row.try_get(index * 2).map_err(|_| DATABASE.to_string())?;
        if value.len() > MAX_FIELD_BYTES {
          return Err(LIMIT.into());
        }
        Value::String(value)
      }
      ("integer", Kind::Integer | Kind::Boolean) => {
        let value: i64 = row.try_get(index * 2).map_err(|_| DATABASE.to_string())?;
        Value::Number(value.into())
      }
      _ => return Err(SCHEMA.into()),
    };
    result.insert(column.name.into(), value);
  }
  Ok(result)
}
