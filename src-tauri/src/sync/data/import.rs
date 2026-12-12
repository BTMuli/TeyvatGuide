//! 有预算和期限的四表补缺、冲突采用与原子事务。
//! @since Beta v0.14.2

#[cfg(test)]
use super::SyncConflictBaselines;
use super::TableKind;
use super::combat::combat_detail;
use super::conflict::{
  business_differences, conflict_baseline, conflict_detail, conflict_record_baseline,
  conflict_row_hash,
};
use super::decode::parse_nested;
use super::normalize::{
  normalize_combat_detail, replace_unsupported_export_images, wish_missing_text,
};
use super::schema::{
  SchemaProjection, SchemaUse, check_projection_rows, check_schema, decode_row, selection,
};
use super::{
  COMPARISON_LIMIT, CONFLICT_STALE, DATABASE, IMPORT_DURATION, IMPORT_TIMEOUT, INVALID, LIMIT,
  MAX_CONFLICT_DETAILS, MAX_FIELD_BYTES, MAX_IMPORT_COMPARISON_BYTES, Records,
  SyncAdoptionDecision, SyncAdoptionPolicy, SyncChallengeTable, SyncConflictKey, SyncImportStats,
  TABLES, Table, UNSUPPORTED_LINEUP,
};
use serde_json::{Map, Value};
use sqlx::{Connection, Sqlite, SqlitePool, Transaction, pool::PoolConnection};
use std::collections::BTreeSet;
use tokio::time::{Instant, timeout_at};

/// 只读取并限额核对本次传入主键对应的行；祈愿表仅按全局 id 检索。
/// @since Beta v0.14.2
pub(super) async fn existing_row(
  tx: &mut Transaction<'_, Sqlite>,
  table: &Table,
  projection: &SchemaProjection,
  row: &Map<String, Value>,
) -> Result<Option<Map<String, Value>>, String> {
  let condition = if table.kind == TableKind::GachaRecords {
    "\"id\" = $1"
  } else {
    "\"uid\" = $1 AND \"id\" = $2"
  };
  let sql = format!(
    "SELECT {} FROM main.\"{}\" WHERE {}",
    selection(table, projection),
    table.name,
    condition
  );
  // 只拼接编译期列和固定主键条件；远端主键值在后面绑定。
  let query = sqlx::query(sqlx::AssertSqlSafe(sql));
  let found = if table.kind == TableKind::GachaRecords {
    query.bind(row["id"].as_str().unwrap()).fetch_optional(&mut **tx).await
  } else {
    query
      .bind(row["uid"].as_str().unwrap())
      .bind(row["id"].as_i64().unwrap())
      .fetch_optional(&mut **tx)
      .await
  }
  .map_err(|_| DATABASE.to_string())?;
  found.map(|r| decode_row(table, &r)).transpose()
}

/// 只绑定目标有的同步列，并按本机格式写入缺值；扩展列使用默认值，不覆盖旧记录。
/// @since Beta v0.14.2
pub(super) async fn insert_record(
  tx: &mut Transaction<'_, Sqlite>,
  table: &Table,
  projection: &SchemaProjection,
  row: &Map<String, Value>,
) -> Result<(), String> {
  let columns: Vec<_> =
    table.columns.iter().filter(|c| !projection.missing.contains(&c.name)).collect();
  let names = columns.iter().map(|c| format!("\"{}\"", c.name)).collect::<Vec<_>>().join(", ");
  let params = (1..=columns.len()).map(|n| format!("${n}")).collect::<Vec<_>>().join(", ");
  // 语句级 ABORT 覆盖表上可能存在的 ON CONFLICT REPLACE / IGNORE 等策略。
  let sql = format!("INSERT OR ABORT INTO main.\"{}\" ({names}) VALUES ({params})", table.name);
  // 列名仅来自 TABLES，参数占位符只由列数生成；所有记录值均绑定。
  let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
  for col in columns {
    let value = &row[col.name];
    query = if value.is_null() {
      query.bind(wish_missing_text(table, col.name))
    } else if let Some(s) = value.as_str() {
      query.bind(s.to_owned())
    } else if let Some(i) = value.as_i64() {
      query.bind(i)
    } else {
      return Err(INVALID.into());
    };
  }
  let result = query.execute(&mut **tx).await.map_err(|_| DATABASE.to_string())?;
  if result.rows_affected() != 1 {
    return Err(DATABASE.into());
  }
  Ok(())
}

/// 采用完整远端详情时保留本机外链或其缺省状态，不合并本机其他详情字段。
/// @since Beta v0.14.2
fn adopted_combat_detail(
  existing: &Map<String, Value>,
  incoming: &Map<String, Value>,
) -> Result<String, String> {
  let mut local = parse_nested(&existing["detail"]).ok_or(UNSUPPORTED_LINEUP)?;
  let fields = local.as_object_mut().ok_or(UNSUPPORTED_LINEUP)?;
  let link = fields.remove("lineup_link");
  match &link {
    Some(Value::String(link)) if link.is_empty() => {
      return Ok(incoming["detail"].as_str().ok_or(INVALID)?.to_owned());
    }
    Some(Value::String(_)) => {}
    None | Some(Value::Null) => {
      // 只有按导出规则可读的详情才可保留缺失或 null，损坏对象仍须回滚。
      normalize_combat_detail(fields);
      replace_unsupported_export_images(&mut local, "detail");
      let stat = parse_nested(&existing["stat"]).ok_or(UNSUPPORTED_LINEUP)?;
      if !combat_detail(&local, &stat) {
        return Err(UNSUPPORTED_LINEUP.into());
      }
    }
    Some(_) => return Err(UNSUPPORTED_LINEUP.into()),
  }
  let mut detail = parse_nested(&incoming["detail"]).ok_or(INVALID)?;
  let fields = detail.as_object_mut().ok_or(INVALID)?;
  if let Some(link) = link {
    fields.insert("lineup_link".into(), link);
  } else {
    fields.remove("lineup_link");
  }
  let encoded = serde_json::to_string(&detail).map_err(|_| INVALID.to_string())?;
  if encoded.len() > MAX_FIELD_BYTES {
    return Err(LIMIT.into());
  }
  Ok(encoded)
}

/// 定向更新高难的非主键协议列并保留本机外链；ABORT 禁止替换其他本机行。
/// @since Beta v0.14.2
async fn update_challenge_record(
  tx: &mut Transaction<'_, Sqlite>,
  table: &Table,
  projection: &SchemaProjection,
  existing: &Map<String, Value>,
  row: &Map<String, Value>,
) -> Result<(), String> {
  SyncChallengeTable::from_table(table).ok_or(INVALID)?;
  let combat_detail = if table.kind == TableKind::RoleCombat {
    Some(adopted_combat_detail(existing, row)?)
  } else {
    None
  };
  let columns: Vec<_> = table
    .columns
    .iter()
    .filter(|column| column.pk == 0 && !projection.missing.contains(&column.name))
    .collect();
  let assignments = columns
    .iter()
    .enumerate()
    .map(|(index, column)| format!("\"{}\" = ${}", column.name, index + 1))
    .collect::<Vec<_>>()
    .join(", ");
  let sql = format!(
    "UPDATE OR ABORT main.\"{}\" SET {assignments} WHERE \"uid\" = ${} AND \"id\" = ${}",
    table.name,
    columns.len() + 1,
    columns.len() + 2,
  );
  // 标识符仅取自 TABLES；只绑定已通过原版本完整校验的战绩，不使用 REPLACE。
  let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
  for column in columns {
    let value = &row[column.name];
    query = if let Some(detail) = combat_detail.as_deref().filter(|_| column.name == "detail") {
      query.bind(detail)
    } else if value.is_null() {
      query.bind(None::<String>)
    } else if let Some(text) = value.as_str() {
      query.bind(text)
    } else if let Some(integer) = value.as_i64() {
      query.bind(integer)
    } else {
      return Err(INVALID.into());
    };
  }
  let result = query
    .bind(row["uid"].as_str().unwrap())
    .bind(row["id"].as_i64().unwrap())
    .execute(&mut **tx)
    .await
    .map_err(|_| DATABASE.to_string())?;
  if result.rows_affected() != 1 {
    return Err(DATABASE.into());
  }
  Ok(())
}

/// 同一事务内查重并生成完整基线；默认补缺，采用只更新所选类型的既有冲突。
/// @since Beta v0.14.2
async fn import_transaction(
  tx: &mut Transaction<'_, Sqlite>,
  records: &Records,
  budget: &mut ImportBudget,
  policy: Option<&SyncAdoptionPolicy>,
) -> Result<SyncImportStats, String> {
  let mut result = SyncImportStats::default();
  let mut seen_records = BTreeSet::new();
  if records.len() != TABLES.len() {
    return Err(INVALID.into());
  }
  let mut projections = Vec::with_capacity(TABLES.len());
  for (table, rows) in TABLES.iter().zip(records) {
    budget.check_time()?;
    let usage = if policy.is_some() { SchemaUse::Adopt } else { SchemaUse::Import };
    let projection = check_schema(tx, table, usage).await?;
    check_projection_rows(table, &projection, rows)?;
    projections.push((table, rows, projection));
  }
  // 每表至多保留一页候选，最后按轮次分配全局名额，避免祈愿挤掉全部高难明细。
  let mut candidates = Vec::new();
  let mut total_conflicts = 0;
  for (table, rows, ref projection) in projections {
    let challenge = SyncChallengeTable::from_table(table);
    let expected_baseline =
      policy.and_then(|selected| challenge.and_then(|key| selected.bulk_baselines.get(&key)));
    let mut original_conflict_rows = Vec::new();
    let mut remaining_conflict_rows = Vec::new();
    let stats = match table.kind {
      TableKind::GachaRecords => &mut result.gacha_records,
      TableKind::SpiralAbyss => &mut result.spiral_abyss,
      TableKind::RoleCombat => &mut result.role_combat,
      TableKind::HardChallenge => &mut result.hard_challenge,
    };
    for row in rows {
      budget.check_time()?;
      let existing = existing_row(tx, table, projection, row).await?;
      budget.check_time()?;
      match existing {
        None if policy.is_none() => {
          insert_record(tx, table, projection, row).await?;
          stats.inserted += 1;
        }
        None => {}
        Some(existing) => {
          budget.charge_comparison(&existing, row)?;
          let key = challenge.map(|table| SyncConflictKey {
            table,
            uid: row["uid"].as_str().unwrap().to_owned(),
            id: row["id"].as_i64().unwrap().to_string(),
          });
          let requested =
            key.as_ref().and_then(|key| policy.and_then(|policy| policy.records.get(key)));
          let include = stats.conflicts < MAX_CONFLICT_DETAILS as u64;
          let fields = business_differences(table, projection, &existing, row, include);
          if fields.is_empty() {
            if requested.is_some() {
              return Err(CONFLICT_STALE.into());
            }
            stats.identical += 1;
          } else {
            let decision = match (policy, expected_baseline, requested) {
              (None, _, _) => SyncAdoptionDecision::KeepLocal,
              (Some(_), Some(_), Some(record)) => match record.decision {
                SyncAdoptionDecision::KeepLocal => SyncAdoptionDecision::KeepLocal,
                SyncAdoptionDecision::AdoptSnapshot => return Err(INVALID.into()),
              },
              (Some(_), Some(_), None) => SyncAdoptionDecision::AdoptSnapshot,
              (Some(_), None, Some(record)) => match record.decision {
                SyncAdoptionDecision::KeepLocal => return Err(INVALID.into()),
                SyncAdoptionDecision::AdoptSnapshot => SyncAdoptionDecision::AdoptSnapshot,
              },
              (Some(_), None, None) => SyncAdoptionDecision::KeepLocal,
            };
            if let (Some(key), Some(record)) = (&key, requested) {
              if !conflict_record_baseline(table, &existing).eq_ignore_ascii_case(&record.baseline)
              {
                return Err(CONFLICT_STALE.into());
              }
              seen_records.insert(key.clone());
            }
            if challenge.is_some() {
              let keep = decision == SyncAdoptionDecision::KeepLocal;
              if keep || expected_baseline.is_some() {
                let hash = conflict_row_hash(table, &existing)?;
                if expected_baseline.is_some() {
                  original_conflict_rows.push(hash);
                }
                if keep {
                  remaining_conflict_rows.push(hash);
                }
              }
            }
            match decision {
              SyncAdoptionDecision::AdoptSnapshot => {
                update_challenge_record(tx, table, projection, &existing, row).await?;
                stats.adopted += 1;
              }
              SyncAdoptionDecision::KeepLocal => {
                stats.conflicts += 1;
                if include {
                  candidates
                    .push((stats.conflicts, conflict_detail(table, &fields, &existing, row)));
                }
              }
            }
          }
        }
      }
    }
    total_conflicts += stats.conflicts;
    if let Some(challenge) = challenge {
      if let Some(expected) = expected_baseline {
        // 更新尚未提交；完整冲突集合不一致时回滚本次操作。
        if !expected.eq_ignore_ascii_case(&conflict_baseline(table, original_conflict_rows)) {
          return Err(CONFLICT_STALE.into());
        }
      }
      result
        .conflict_baselines
        .insert(challenge, conflict_baseline(table, remaining_conflict_rows));
    }
  }
  if let Some(policy) = policy {
    if policy.records.keys().any(|key| !seen_records.contains(key)) {
      return Err(CONFLICT_STALE.into());
    }
  }
  candidates.sort_by_key(|(rank, _)| *rank);
  result.conflict_details =
    candidates.into_iter().take(MAX_CONFLICT_DETAILS).map(|(_, detail)| detail).collect();
  result.omitted_conflicts = total_conflicts - result.conflict_details.len() as u64;
  Ok(result)
}

/// 累计同键比较的两侧输入大小与本机合并期限，独立于冲突明细上限。
/// @since Beta v0.14.2
struct ImportBudget {
  comparison_bytes: usize,
  deadline: Instant,
}

impl ImportBudget {
  /// 停止开始新的 SQL 或 Rust 比较工作，并禁止过期提交。
  /// @since Beta v0.14.2
  fn check_time(&self) -> Result<(), String> {
    if Instant::now() < self.deadline { Ok(()) } else { Err(IMPORT_TIMEOUT.into()) }
  }

  /// 在比较、复制和重解析前计量两侧字段；每行只进行固定次数的这些操作。
  /// @since Beta v0.14.2
  fn charge_comparison(
    &mut self,
    local: &Map<String, Value>,
    snapshot: &Map<String, Value>,
  ) -> Result<(), String> {
    for value in local.values().chain(snapshot.values()) {
      let bytes = value.as_str().map_or(size_of::<i64>(), str::len);
      self.comparison_bytes = self.comparison_bytes.checked_sub(bytes).ok_or(COMPARISON_LIMIT)?;
    }
    Ok(())
  }
}

/// 连接只有在还原提交检查、事务已知结束后才能重新借给其他操作。
/// @since Beta v0.14.2
struct ImportConnection {
  conn: PoolConnection<Sqlite>,
  discard: bool,
}

impl Drop for ImportConnection {
  /// 错误或取消时关闭仍带检查器或状态不明的连接，不污染共享池。
  /// @since Beta v0.14.2
  fn drop(&mut self) {
    if self.discard {
      self.conn.close_on_drop();
    }
  }
}

/// 从等待数据库连接开始计时；预校验和 WebDAV 下载不占此期限。
/// @since Beta v0.14.2
pub(super) async fn import_into_pool(
  pool: &SqlitePool,
  records: &Records,
) -> Result<SyncImportStats, String> {
  import_into_pool_with_adoption_policy(
    pool,
    records,
    None,
    MAX_IMPORT_COMPARISON_BYTES,
    Instant::now() + IMPORT_DURATION,
  )
  .await
}

/// 仅测试补缺时调整预算和期限。
/// @since Beta v0.14.2
#[cfg(test)]
pub(super) async fn import_into_pool_with_limits(
  pool: &SqlitePool,
  records: &Records,
  comparison_bytes: usize,
  deadline: Instant,
) -> Result<SyncImportStats, String> {
  import_into_pool_with_adoption_policy(pool, records, None, comparison_bytes, deadline).await
}

/// 仅测试整表采用时由冲突基线构造策略。
/// @since Beta v0.14.2
#[cfg(test)]
pub(super) async fn import_into_pool_with_policy(
  pool: &SqlitePool,
  records: &Records,
  expected: Option<&SyncConflictBaselines>,
  comparison_bytes: usize,
  deadline: Instant,
) -> Result<SyncImportStats, String> {
  let policy = expected.map(SyncAdoptionPolicy::from_bulk);
  import_into_pool_with_adoption_policy(pool, records, policy.as_ref(), comparison_bytes, deadline)
    .await
}

/// 两种写入策略共用预算、超时、显式回滚和真实提交结果；采用先取得写锁再检查基线。
/// @since Beta v0.14.2
pub(super) async fn import_into_pool_with_adoption_policy(
  pool: &SqlitePool,
  records: &Records,
  policy: Option<&SyncAdoptionPolicy>,
  comparison_bytes: usize,
  deadline: Instant,
) -> Result<SyncImportStats, String> {
  let mut budget = ImportBudget { comparison_bytes, deadline };
  budget.check_time()?;
  let conn = timeout_at(deadline, pool.acquire()).await.map_err(|_| IMPORT_TIMEOUT)?;
  let conn = conn.map_err(|_| DATABASE)?;
  let mut connection = ImportConnection { conn, discard: false };
  budget.check_time()?;
  let begin = if policy.is_some() { "BEGIN IMMEDIATE" } else { "BEGIN" };
  let started =
    timeout_at(deadline, connection.conn.begin_with(begin)).await.map_err(|_| IMPORT_TIMEOUT)?;
  let mut tx = started.map_err(|_| DATABASE)?;
  let work = async {
    let stats = import_transaction(&mut tx, records, &mut budget, policy).await?;
    budget.check_time()?;
    let mut handle = tx.lock_handle().await.map_err(|_| DATABASE.to_string())?;
    budget.check_time()?;
    // 提交可能因读锁等待。到期后 SQLite 在开始持久化前拒绝并回滚写事务。
    connection.discard = true;
    handle.set_commit_hook(move || Instant::now() < deadline);
    Ok(stats)
  };
  let outcome = timeout_at(deadline, work).await.unwrap_or_else(|_| Err(IMPORT_TIMEOUT.into()));
  let stats = match outcome {
    Ok(stats) => stats,
    Err(error) => {
      connection.discard = tx.rollback().await.is_err();
      return Err(error);
    }
  };
  // 一旦发出了 COMMIT，必须读取它的真实结果，不能超时丢弃 future 却声称未写入。
  if tx.commit().await.is_err() {
    return Err(budget.check_time().err().unwrap_or_else(|| DATABASE.into()));
  }
  if let Ok(mut handle) = connection.conn.lock_handle().await {
    handle.remove_commit_hook();
    connection.discard = false;
  }
  Ok(stats)
}
