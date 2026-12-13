//! 有界的四表同步快照；默认只补缺，明确采用时仅更新基线一致的所选高难冲突。
//! @since Beta v0.14.2

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::SqlitePool;
use std::{collections::BTreeMap, time::Duration};
use tauri_plugin_sql::{DbInstances, DbPool};
use tokio::time::Instant;

mod abyss;
mod challenge;
mod combat;
mod conflict;
mod decode;
mod export;
mod fingerprint;
mod import;
mod normalize;
mod schema;
mod snapshot;
mod value;

#[cfg(test)]
use export::export_from_pool;
use export::export_from_pool_prepared;
pub(crate) use fingerprint::BusinessFingerprint;
#[cfg(test)]
use import::import_into_pool_with_policy;
use import::{import_into_pool, import_into_pool_with_adoption_policy};
use snapshot::validate_snapshot;

#[cfg(test)]
use {
  combat::{COMBAT_FIGHT_SUMMARIES, combat_detail, combat_effect, combat_round, combat_stat},
  conflict::conflict_baseline,
  decode::{DecodeBudget, parse_nested},
  export::export_from_pool_with_limits,
  import::{existing_row, import_into_pool_with_limits, insert_record},
  normalize::normalize_export_record,
  schema::{SchemaUse, check_schema, decode_row, selection},
  snapshot::{validate_record, validate_snapshot_with_limits},
  sqlx::{Connection, Row},
  value::{marked_game_text, safe_image, safe_text},
};

const DATABASE_URL: &str = "sqlite:TeyvatGuide.db";
const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
const MAX_FIELD_BYTES: usize = 1024 * 1024;
const MAX_ROWS: usize = 100_000;
// 计数外层值及所有内嵌 JSON，独立于原始报文的字节数。
const MAX_SNAPSHOT_NODES: usize = 1_500_000;
const MAX_ARRAY: usize = 256;
pub(crate) const MAX_CONFLICT_DETAILS: usize = 20;
const MAX_CONFLICT_NAME_BYTES: usize = 96;
const MAX_IMPORT_COMPARISON_BYTES: usize = 64 * 1024 * 1024;
const IMPORT_DURATION: Duration = Duration::from_secs(30);
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
const IMAGE_PLACEHOLDER: &str = "/UI/app/empty.webp";
// 记录协议版本独立于 SQLite 表结构版本和应用版本；当前只发布完整 v3 格式。
pub(crate) const SNAPSHOT_VERSION: u64 = 3;
const MAX_CHALLENGE_SECONDS: i64 = 1_000_000;
const INVALID: &str = "SYNC_INVALID：同步数据无效或包含不受支持的字段；未更改数据库";
const VERSION_UNSUPPORTED: &str =
  "SYNC_VERSION_UNSUPPORTED：快照版本不受支持，请更新 TeyvatGuide；未更改数据库";
const SCHEMA: &str = "SYNC_SCHEMA：数据库表结构不受支持；未更改数据库";
const DATABASE: &str = "SYNC_DATABASE：数据库操作失败；未应用同步数据";
const LIMIT: &str = "SYNC_LIMIT：同步数据超过大小或数量限制；未更改数据库";
const COMPARISON_LIMIT: &str = "SYNC_LIMIT：同键记录累计比对量超过限制；未更改数据库";
const IMPORT_TIMEOUT: &str = "SYNC_TIMEOUT：本机数据库合并超时；未更改数据库";
const CONFLICT_STALE: &str = "SYNC_CONFLICT_STALE：本机战绩已变化，请重新拉取并确认。";
const PUBLISH_LIMIT: &str = "SYNC_LIMIT：本机记录超出快照的大小或数量限制（单包最多 16 MiB）；没有上传记录或更改本机数据库，请先保留完整备份";
const EMPTY: &str = "SYNC_EMPTY：没有可同步的记录；未生成快照";
const STATE: &str = "SYNC_STATE：应用数据库尚未加载或不是 SQLite";
const LEGACY_CHALLENGE: &str =
  "SYNC_LEGACY_CHALLENGE：旧幽境危战记录缺少可读取的详情；未应用同步数据";
const UNSUPPORTED_LINEUP: &str =
  "SYNC_UNSUPPORTED_LINEUP：剧诗记录包含不受支持的阵容链接；未应用同步数据";

/// 受支持的 SQLite 存储类型。
/// @since Beta v0.14.2
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
  Text,
  Json,
  Integer,
  Boolean,
}

/// 固定列、SQLite 类型、允许的业务空值及预期主键位置。
/// @since Beta v0.14.2
struct Column {
  name: &'static str,
  kind: Kind,
  nullable: bool,
  pk: i64,
}

macro_rules! col {
  ($name:literal, $kind:ident) => {
    col!($name, $kind, 0)
  };
  ($name:literal, $kind:ident, null) => {
    Column { name: $name, kind: Kind::$kind, nullable: true, pk: 0 }
  };
  ($name:literal, $kind:ident, $pk:literal) => {
    Column { name: $name, kind: Kind::$kind, nullable: false, pk: $pk }
  };
}

const GACHA: &[Column] = &[
  col!("id", Text, 1),
  col!("uid", Text),
  col!("gachaType", Text),
  col!("uigfType", Text),
  col!("time", Text),
  col!("itemId", Text, null),
  col!("name", Text),
  col!("type", Text, null),
  col!("rank", Text, null),
  col!("count", Text),
  col!("updated", Text),
];
const ABYSS: &[Column] = &[
  col!("uid", Text, 1),
  col!("id", Integer, 2),
  col!("startTime", Text),
  col!("endTime", Text),
  col!("totalBattleTimes", Integer),
  col!("totalWinTimes", Integer),
  col!("maxFloor", Text),
  col!("totalStar", Integer),
  col!("isUnlock", Boolean),
  col!("revealRank", Json),
  col!("defeatRank", Json),
  col!("damageRank", Json),
  col!("takeDamageRank", Json),
  col!("normalSkillRank", Json),
  col!("energySkillRank", Json),
  col!("floors", Json),
  col!("skippedFloor", Text, null),
  col!("updated", Text),
];
const COMBAT: &[Column] = &[
  col!("uid", Text, 1),
  col!("id", Integer, 2),
  col!("startTime", Text),
  col!("endTime", Text),
  col!("hasData", Boolean),
  col!("hasDetailData", Boolean),
  col!("stat", Json),
  col!("detail", Json),
  col!("updated", Text),
];
const CHALLENGE: &[Column] = &[
  col!("uid", Text, 1),
  col!("id", Integer, 2),
  col!("startTime", Text),
  col!("endTime", Text),
  col!("name", Text),
  col!("single", Json),
  col!("mp", Json),
  col!("blings", Json),
  col!("updated", Text),
];

/// 内部逻辑使用穷尽匹配，表名字符串仅用于数据库、协议和展示。
/// @since Beta v0.14.2
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableKind {
  GachaRecords,
  SpiralAbyss,
  RoleCombat,
  HardChallenge,
}

/// 白名单表及其完整列。
/// @since Beta v0.14.2
struct Table {
  kind: TableKind,
  name: &'static str,
  columns: &'static [Column],
}

macro_rules! table {
  ($name:ident, $columns:ident) => {
    Table { kind: TableKind::$name, name: stringify!($name), columns: $columns }
  };
}

const TABLES: &[Table] = &[
  table!(GachaRecords, GACHA),
  table!(SpiralAbyss, ABYSS),
  table!(RoleCombat, COMBAT),
  table!(HardChallenge, CHALLENGE),
];

/// 不含记录值和 UID 的单表导入统计。
/// @since Beta v0.14.2
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTableStats {
  pub inserted: u64,
  pub identical: u64,
  pub conflicts: u64,
  pub adopted: u64,
}

/// 可明确采用的高难类型白名单；Serde 名称同时作为 IPC 对象键，不接受祈愿。
/// @since Beta v0.14.2
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub(crate) enum SyncChallengeTable {
  SpiralAbyss,
  RoleCombat,
  HardChallenge,
}

impl SyncChallengeTable {
  /// 只把已知三张高难表映射为可采用类型。
  /// @since Beta v0.14.2
  fn from_table(table: &Table) -> Option<Self> {
    match table.kind {
      TableKind::SpiralAbyss => Some(Self::SpiralAbyss),
      TableKind::RoleCombat => Some(Self::RoleCombat),
      TableKind::HardChallenge => Some(Self::HardChallenge),
      TableKind::GachaRecords => None,
    }
  }
}

/// 每种高难类型的完整本机冲突集合摘要，不携带战绩或未同步的扩展列。
/// @since Beta v0.14.2
pub(crate) type SyncConflictBaselines = BTreeMap<SyncChallengeTable, String>;

/// 逐条冲突操作的稳定主键；仅包含三张允许同步的高难记录表。
/// @since Beta v0.14.2
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct SyncConflictKey {
  pub(crate) table: SyncChallengeTable,
  pub(crate) uid: String,
  pub(crate) id: String,
}

/// 逐条冲突的明确操作。
/// @since Beta v0.14.2
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SyncAdoptionDecision {
  KeepLocal,
  AdoptSnapshot,
}

/// 一条逐条冲突选择及其提交前的本机行基线。
/// @since Beta v0.14.2
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SyncAdoptionRecord {
  pub(crate) baseline: String,
  pub(crate) decision: SyncAdoptionDecision,
}

/// 采用请求中的来源与冲突摘要均为 64 位十六进制文本。
/// @since Beta v0.14.2
pub(crate) fn valid_adoption_digest(value: &str) -> bool {
  value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// 兼容整表基线并支持逐条例外的原子采用策略。
/// @since Beta v0.14.2
#[derive(Clone, Debug, Default)]
pub(crate) struct SyncAdoptionPolicy {
  pub(crate) bulk_baselines: SyncConflictBaselines,
  pub(crate) records: BTreeMap<SyncConflictKey, SyncAdoptionRecord>,
}

impl SyncAdoptionPolicy {
  /// 在构造采用策略时检查整表基线和请求条数，事务内仍核对实际内容。
  /// @since Beta v0.14.2
  pub(crate) fn new(bulk_baselines: SyncConflictBaselines, record_count: usize) -> Option<Self> {
    if (bulk_baselines.is_empty() && record_count == 0)
      || record_count > MAX_CONFLICT_DETAILS
      || !bulk_baselines.values().all(|digest| valid_adoption_digest(digest))
    {
      return None;
    }
    Some(Self { bulk_baselines, records: BTreeMap::new() })
  }

  /// 仅供底层整表采用测试构造既有策略。
  /// @since Beta v0.14.2
  #[cfg(test)]
  fn from_bulk(expected: &SyncConflictBaselines) -> Self {
    Self { bulk_baselines: expected.clone(), records: BTreeMap::new() }
  }
}

/// 按表汇总的导入结果、有界冲突明细及完整冲突基线。
/// @since Beta v0.14.2
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncImportStats {
  pub gacha_records: SyncTableStats,
  pub spiral_abyss: SyncTableStats,
  pub role_combat: SyncTableStats,
  pub hard_challenge: SyncTableStats,
  conflict_details: Vec<SyncConflictDetail>,
  omitted_conflicts: u64,
  pub(crate) conflict_baselines: SyncConflictBaselines,
}

/// 快照中冲突记录的定位信息与实际不同的业务字段，不携带原始记录。
/// @since Beta v0.14.2
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncConflictDetail {
  table: &'static str,
  uid: String,
  id: String,
  time: String,
  end_time: Option<String>,
  record_baseline: Option<String>,
  changes: Vec<SyncConflictChange>,
}

/// 只允许固定的同步字段名；结构化内容和不允许展示的值仅报告字段名。
/// @since Beta v0.14.2
#[derive(Serialize)]
struct SyncConflictChange {
  field: &'static str,
  #[serde(skip_serializing_if = "Option::is_none")]
  values: Option<SyncConflictValues>,
}

/// 仅在两侧都符合展示白名单时返回可比较的值。
/// @since Beta v0.14.2
#[derive(Serialize)]
struct SyncConflictValues {
  local: SyncConflictValue,
  snapshot: SyncConflictValue,
}

/// 专用标量，不允许传出任意 JSON 值。
/// @since Beta v0.14.2
#[derive(Serialize)]
#[serde(untagged)]
enum SyncConflictValue {
  Text(String),
  Integer(i64),
  Boolean(bool),
  Unset,
}

/// 已验证快照的四表记录，与 TABLES 顺序一致。
/// @since Beta v0.14.2
type Records = Vec<Vec<Map<String, Value>>>;

/// 同一事务生成的完整 v3 快照，只有更新已有 current 时需要去重指纹。
/// @since Beta v0.14.2
pub(crate) struct PreparedSnapshot {
  pub(crate) snapshot: String,
  pub(crate) fingerprint: Option<BusinessFingerprint>,
}

/// 已验证快照中四张同步表的记录数量。
/// @since Beta v0.14.2
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SnapshotSummaryCounts {
  pub(crate) gacha_records: u64,
  pub(crate) spiral_abyss: u64,
  pub(crate) role_combat: u64,
  pub(crate) hard_challenge: u64,
}

/// 从 SQL 插件获取唯一的应用数据库池。
/// @since Beta v0.14.2
async fn sqlite_pool(instances: &DbInstances) -> Result<SqlitePool, String> {
  let instances = instances.0.read().await;
  match instances.get(DATABASE_URL) {
    Some(DbPool::Sqlite(pool)) => Ok(pool.clone()),
    #[allow(unreachable_patterns)]
    _ => Err(STATE.into()),
  }
}

/// 仅供受 ACL 保护的手动上传流程读取四表快照。
/// @since Beta v0.14.2
#[cfg(test)]
pub(crate) async fn export_sync_snapshot_internal(
  instances: &DbInstances,
) -> Result<String, String> {
  export_from_pool(&sqlite_pool(instances).await?)
    .await
    .map_err(|error| if error == LIMIT { PUBLISH_LIMIT.into() } else { error })
}

/// 生产发布按需在同一次导出中计算指纹，避免重新读取数据库或解析快照。
/// @since Beta v0.14.2
pub(crate) async fn export_sync_snapshot_prepared_internal(
  instances: &DbInstances,
  compare_existing: bool,
) -> Result<PreparedSnapshot, String> {
  export_from_pool_prepared(&sqlite_pool(instances).await?, compare_existing)
    .await
    .map_err(|error| if error == LIMIT { PUBLISH_LIMIT.into() } else { error })
}

/// 仅供受 ACL 保护的手动合并流程，写库之前验证完整快照。
/// @since Beta v0.14.2
pub(crate) async fn import_sync_snapshot_internal(
  instances: &DbInstances,
  snapshot: &str,
) -> Result<SyncImportStats, String> {
  let rows = validate_snapshot(snapshot)?;
  import_into_pool(&sqlite_pool(instances).await?, &rows).await
}

/// 将原有整表采用测试转到同一策略入口。
/// @since Beta v0.14.2
#[cfg(test)]
async fn adopt_sync_snapshot_internal(
  instances: &DbInstances,
  snapshot: &str,
  expected: &SyncConflictBaselines,
) -> Result<SyncImportStats, String> {
  let policy = SyncAdoptionPolicy::new(expected.clone(), 0).ok_or(INVALID)?;
  adopt_sync_snapshot_with_policy_internal(instances, snapshot, &policy).await
}

/// 仅供明确确认后的采用流程；以同一事务执行整表默认和逐条操作。
/// @since Beta v0.14.2
pub(crate) async fn adopt_sync_snapshot_with_policy_internal(
  instances: &DbInstances,
  snapshot: &str,
  policy: &SyncAdoptionPolicy,
) -> Result<SyncImportStats, String> {
  let rows = validate_snapshot(snapshot)?;
  import_into_pool_with_adoption_policy(
    &sqlite_pool(instances).await?,
    &rows,
    Some(policy),
    MAX_IMPORT_COMPARISON_BYTES,
    Instant::now() + IMPORT_DURATION,
  )
  .await
}

/// 只返回完整快照业务结构是否有效，不将验证错误或记录内容暴露给网络扫描层。
/// @since Beta v0.14.2
pub(crate) fn validate_snapshot_for_directory(snapshot: &str) -> bool {
  validate_snapshot(snapshot).is_ok()
}

/// 校验快照并返回四张同步表的记录数量；不访问本机数据库或重复解析快照。
/// @since Beta v0.14.2
pub(crate) fn validate_snapshot_counts(snapshot: &str) -> Result<SnapshotSummaryCounts, String> {
  let mut counts = SnapshotSummaryCounts::default();
  for (table, rows) in TABLES.iter().zip(validate_snapshot(snapshot)?) {
    let count = rows.len() as u64;
    match table.kind {
      TableKind::GachaRecords => counts.gacha_records = count,
      TableKind::SpiralAbyss => counts.spiral_abyss = count,
      TableKind::RoleCombat => counts.role_combat = count,
      TableKind::HardChallenge => counts.hard_challenge = count,
    }
  }
  Ok(counts)
}

/// 校验远端快照并从同一批四表记录构造业务指纹，不访问本机数据库。
/// @since Beta v0.14.2
pub(crate) fn validate_snapshot_fingerprint(snapshot: &str) -> Result<BusinessFingerprint, String> {
  let records = validate_snapshot(snapshot)?;
  BusinessFingerprint::from_records(records)
}

#[cfg(test)]
#[path = "../../tests/record_sync/e2e.rs"]
mod e2e_tests;

#[cfg(test)]
#[path = "../../tests/record_sync/data.rs"]
mod tests;
