//! 有界的四表同步快照；默认只补缺，明确采用时仅更新基线一致的所选高难冲突。
//! @since Beta v0.14.2

use chrono::{DateTime, Datelike, FixedOffset, SecondsFormat, Timelike};
use futures_util::TryStreamExt;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use sqlx::{Connection, Row, Sqlite, SqlitePool, Transaction, pool::PoolConnection};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::time::Duration;
use tauri_plugin_sql::{DbInstances, DbPool};
use tokio::time::{Instant, timeout_at};

const DATABASE_URL: &str = "sqlite:TeyvatGuide.db";
const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
const MAX_FIELD_BYTES: usize = 1024 * 1024;
const MAX_ROWS: usize = 100_000;
// 计数外层值及所有内嵌 JSON，独立于原始报文的字节数。
const MAX_SNAPSHOT_NODES: usize = 1_500_000;
const MAX_ARRAY: usize = 256;
const MAX_CONFLICT_DETAILS: usize = 20;
const MAX_CONFLICT_NAME_BYTES: usize = 96;
const MAX_IMPORT_COMPARISON_BYTES: usize = 64 * 1024 * 1024;
const IMPORT_DURATION: Duration = Duration::from_secs(30);
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
const IMAGE_PLACEHOLDER: &str = "/UI/app/empty.webp";
// 记录协议版本独立于 SQLite 表结构版本和应用版本。旧版数据规则不随新版扩展。
pub(crate) const SNAPSHOT_V1: u64 = 1;
pub(crate) const SNAPSHOT_V2: u64 = 2;
pub(crate) const SNAPSHOT_V3: u64 = 3;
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

/// 白名单表及其完整列。
/// @since Beta v0.14.2
struct Table {
  name: &'static str,
  columns: &'static [Column],
}

const TABLES: &[Table] = &[
  Table { name: "GachaRecords", columns: GACHA },
  Table { name: "SpiralAbyss", columns: ABYSS },
  Table { name: "RoleCombat", columns: COMBAT },
  Table { name: "HardChallenge", columns: CHALLENGE },
];

/// 源库只读取白名单字段；仅补缺路径要求未同步的目标列能提供默认值。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
enum SchemaUse {
  Export,
  Import,
  Adopt,
}

/// 同一读取或写入事务内生效的、由固定协议列构成的 SQLite 投影。
/// @since Beta v0.14.2
struct SchemaProjection {
  missing: Vec<&'static str>,
  required: Vec<&'static str>,
}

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
    match table.name {
      "SpiralAbyss" => Some(Self::SpiralAbyss),
      "RoleCombat" => Some(Self::RoleCombat),
      "HardChallenge" => Some(Self::HardChallenge),
      _ => None,
    }
  }
}

/// 每种高难类型的完整本机冲突集合摘要，不携带战绩或未同步的扩展列。
/// @since Beta v0.14.2
pub(crate) type SyncConflictBaselines = BTreeMap<SyncChallengeTable, String>;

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

/// 解码前逐项扣除的节点和行预算；只向调用方返回固定错误。
/// @since Beta v0.14.2
struct DecodeBudget {
  nodes: usize,
  rows: usize,
  rejection: Option<&'static str>,
}

impl DecodeBudget {
  /// 为整包或单个本机 JSON 字段创建预算。
  /// @since Beta v0.14.2
  fn new(nodes: usize, rows: usize) -> Self {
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
enum JsonShape {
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
          Some(SNAPSHOT_V1 | SNAPSHOT_V2 | SNAPSHOT_V3) => {}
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
fn parse_json(input: &str, limit: usize) -> Result<Value, String> {
  parse_bounded_json(input, limit, JsonShape::Nested, &mut DecodeBudget::new(MAX_SNAPSHOT_NODES, 0))
}

/// 在分配 JSON 树的过程中应用预算；Serde 自带的嵌套深度限制仍然启用。
/// @since Beta v0.14.2
fn parse_bounded_json(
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
pub(crate) async fn export_sync_snapshot_internal(
  instances: &DbInstances,
) -> Result<String, String> {
  export_from_pool(&sqlite_pool(instances).await?)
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

/// 仅供明确确认后的采用流程；完整校验快照并在同一写事务内核对本机基线。
/// @since Beta v0.14.2
pub(crate) async fn adopt_sync_snapshot_internal(
  instances: &DbInstances,
  snapshot: &str,
  expected: &SyncConflictBaselines,
) -> Result<SyncImportStats, String> {
  if expected.is_empty()
    || expected
      .values()
      .any(|digest| digest.len() != 64 || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
  {
    return Err(INVALID.into());
  }
  let rows = validate_snapshot(snapshot)?;
  import_into_pool_with_policy(
    &sqlite_pool(instances).await?,
    &rows,
    Some(expected),
    MAX_IMPORT_COMPARISON_BYTES,
    Instant::now() + IMPORT_DURATION,
  )
  .await
}

/// 只显示编译期已知的表、字段和原因，不输出实际列名、DDL 或记录。
/// @since Beta v0.14.2
fn schema_problem(table: &Table, field: Option<&'static str>, reason: &'static str) -> String {
  let location =
    field.map_or_else(|| table.name.to_owned(), |name| format!("{}.{name}", table.name));
  format!("SYNC_SCHEMA：{location}（{reason}）；请更新应用和数据库后重试；未更改数据库")
}

/// 按名称将物理表投影到 v1；新增普通字段不加入协议，未知结构仍失败关闭。
/// @since Beta v0.14.2
async fn check_schema(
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
  let legacy_abyss = !has_extra && table.name == "SpiralAbyss" && missing == ["skippedFloor"];
  if !missing.is_empty() && !legacy_abyss {
    return Err(schema_problem(table, missing.first().copied(), "缺少受支持的字段"));
  }
  let triggers: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM main.sqlite_master WHERE type = 'trigger' AND tbl_name = $1 COLLATE NOCASE) + (SELECT count(*) FROM temp.sqlite_master WHERE type = 'trigger' AND tbl_name = $1 COLLATE NOCASE)")
    .bind(table.name).fetch_one(&mut **tx).await.map_err(|_| SCHEMA.to_string())?;
  if triggers != 0 {
    return Err(schema_problem(table, None, "存在不受支持的触发器"));
  }
  let fk = format!("PRAGMA main.foreign_key_list(\"{}\")", table.name);
  if !sqlx::query(sqlx::AssertSqlSafe(fk))
    .fetch_all(&mut **tx)
    .await
    .map_err(|_| SCHEMA.to_string())?
    .is_empty()
  {
    return Err(schema_problem(table, None, "存在不受支持的外键约束"));
  }
  Ok(SchemaProjection { missing, required })
}

/// 无跳层信息在不同深渊表版本中用 NULL 或空串表示。
/// @since Beta v0.14.2
fn no_skipped_floor(value: &Value) -> bool {
  value.is_null() || value.as_str() == Some("")
}

/// 写入前检查所有行都能无损存储；仅允许旧深渊省略无值的跳层字段。
/// @since Beta v0.14.2
fn check_projection_rows(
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

/// 发布前检查会被导出的列，避免将超大字段读入快照。
/// @since Beta v0.14.2
async fn check_export_field_sizes(
  tx: &mut Transaction<'_, Sqlite>,
  table: &Table,
  projection: &SchemaProjection,
) -> Result<(), String> {
  let checks = table
    .columns
    .iter()
    .filter(|column| !projection.missing.contains(&column.name))
    .map(|c| format!("length(CAST(\"{}\" AS BLOB)) > $1", c.name))
    .collect::<Vec<_>>()
    .join(" OR ");
  let sql = format!("SELECT 1 FROM main.\"{}\" WHERE {} LIMIT 1", table.name, checks);
  // 表名和检查列来自 TABLES；字段大小上限仍通过参数绑定。
  if sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql))
    .bind(MAX_FIELD_BYTES as i64)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| DATABASE.to_string())?
    .is_some()
  {
    return Err(LIMIT.into());
  }
  Ok(())
}

/// 按 v1 次序读取值及存储类型；已知旧版缺列只投影为空值，不改变本地表。
/// @since Beta v0.14.2
fn selection(table: &Table, projection: &SchemaProjection) -> String {
  projected_selection(table, projection, false)
}

/// 核对同键记录时在 SQLite 内截住超限值；不把它读进 Rust，也不误当 SQL NULL。
/// @since Beta v0.14.2
fn projected_selection(table: &Table, projection: &SchemaProjection, bounded: bool) -> String {
  table
    .columns
    .iter()
    .map(|c| {
      if projection.missing.contains(&c.name) {
        return "NULL, 'null'".to_owned();
      }
      let column = format!("\"{}\"", c.name);
      if bounded {
        let too_large = format!("length(CAST({column} AS BLOB)) > {MAX_FIELD_BYTES}");
        format!(
          "CASE WHEN {too_large} THEN NULL ELSE {column} END, \
           CASE WHEN {too_large} THEN 'sync_field_limit' ELSE typeof({column}) END"
        )
      } else {
        format!("{column}, typeof({column})")
      }
    })
    .collect::<Vec<_>>()
    .join(", ")
}

/// 无损读取有限大小的一行，仅接受 NULL、文本和预期的整数存储类型。
/// @since Beta v0.14.2
fn decode_row(table: &Table, row: &sqlx::sqlite::SqliteRow) -> Result<Map<String, Value>, String> {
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

/// 使用同一读取事务导出四表；读取结束即释放事务，超出上限时不返回部分结果。
/// @since Beta v0.14.2
async fn export_from_pool(pool: &SqlitePool) -> Result<String, String> {
  let mut tx = pool.begin().await.map_err(|_| DATABASE.to_string())?;
  let mut tables = Map::new();
  let mut total_rows = 0usize;
  let mut bytes = 0usize;
  let mut version = SNAPSHOT_V1;
  for table in TABLES {
    let projection = check_schema(&mut tx, table, SchemaUse::Export).await?;
    check_export_field_sizes(&mut tx, table, &projection).await?;
    let order = if table.name == "GachaRecords" { "\"id\"" } else { "\"uid\", \"id\"" };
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
      if total_rows > MAX_ROWS {
        return Err(LIMIT.into());
      }
      let mut record = decode_row(table, &row)?;
      version = version.max(normalize_export_record(table, &mut record)?);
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
    ("version".into(), Value::from(version)),
    ("tables".into(), Value::Object(tables)),
  ]));
  let serialized = serde_json::to_string(&root).map_err(|_| DATABASE.to_string())?;
  if serialized.len() > MAX_SNAPSHOT_BYTES {
    return Err(LIMIT.into());
  }
  // 直接消费已构造的值，不重新解析刚编码的外层 JSON；仍共用节点预算和业务校验。
  let mut budget = DecodeBudget::new(MAX_SNAPSHOT_NODES, MAX_ROWS);
  let root = StrictDecoder { budget: &mut budget, shape: JsonShape::Snapshot }
    .deserialize(root)
    .map_err(|_| budget.rejection.unwrap_or(INVALID).to_string())?;
  decode_records(root, version, &mut budget)?;
  Ok(serialized)
}

/// 构造本机同步副本并返回所需最低版本；不修改数据库，也不用于外部解码。
/// @since Beta v0.14.2
fn normalize_export_record(table: &Table, row: &mut Map<String, Value>) -> Result<u64, String> {
  if table.name == "GachaRecords" {
    normalize_legacy_wish_fields(row);
    return Ok(SNAPSHOT_V1);
  }
  let columns: &[&str] = match table.name {
    "SpiralAbyss" => &["floors"],
    "RoleCombat" => &["stat", "detail"],
    "HardChallenge" => &["single", "mp", "blings"],
    _ => &[],
  };
  let mut version = SNAPSHOT_V1;
  if table.name == "HardChallenge"
    && ["startTime", "endTime"].iter().any(|field| challenge_utc_time(&row[*field]).is_some())
  {
    version = SNAPSHOT_V3;
  // 排行不需要投影；这里只检测已知省略，完整合法性仍由快照验证统一检查。
  } else if table.name == "SpiralAbyss"
    && ABYSS_RANK_FIELDS.iter().any(|field| {
      let ranks = row.get(*field).and_then(parse_nested);
      json_items(ranks.as_ref()).any(|rank| missing_json_key(rank, "star"))
    })
  {
    version = SNAPSHOT_V3;
  }
  for &column in columns {
    let invalid_column =
      || format!("SYNC_INVALID：{}.{column} 数据格式不受支持；未更改数据库", table.name);
    let raw = row.get_mut(column).ok_or_else(invalid_column)?;
    if table.name == "HardChallenge"
      && (raw.is_null() || raw.as_str().is_some_and(|text| text.trim().is_empty()))
    {
      return Err(LEGACY_CHALLENGE.into());
    }
    let text = raw.as_str().ok_or_else(invalid_column)?;
    let mut value = parse_json(text, MAX_FIELD_BYTES)
      .map_err(|error| if error == INVALID { invalid_column() } else { error })?;
    let mut changed = false;
    if table.name == "SpiralAbyss" {
      changed |= normalize_abyss_optional_details(&mut value);
    } else if table.name == "RoleCombat" && column == "stat" {
      changed |= normalize_legacy_combat_stat(&mut value, &mut version);
    } else if table.name == "RoleCombat" && column == "detail" {
      let detail = value.as_object_mut().ok_or_else(invalid_column)?;
      // 阵容外链不属于可同步的战绩；字段缺失、为空或类型变化时同样不传原值。
      if detail.get("lineup_link").and_then(Value::as_str) != Some("") {
        detail.insert("lineup_link".into(), Value::String(String::new()));
        changed = true;
      }
      if let Some(stat) = detail.get_mut("detail_stat") {
        changed |= normalize_legacy_combat_stat(stat, &mut version);
      }
      if let Some(fight) = detail.get_mut("fight_statisic") {
        changed |= normalize_legacy_combat_fight(fight, &mut version);
      }
      changed |= fill_missing_combat_avatar_images(detail.get_mut("backup_avatars"));
      changed |= normalize_legacy_combat_rounds(detail, &mut version);
    } else if table.name == "HardChallenge" && matches!(column, "single" | "mp") {
      let Some(challenge) = value.as_object_mut() else {
        return Err(
          RecordIssue::Challenge {
            field: column,
            issue: ChallengeV1Issue::at_value(ChallengeV1Reason::Object, &value),
          }
          .message(table),
        );
      };
      // 历史记录可能没有最佳项；保留已有挑战和最佳数据，不生成虚构成绩。
      if !challenge.contains_key("best") {
        challenge.insert("best".into(), Value::Null);
        changed = true;
      }
      changed |= normalize_legacy_challenge_dps(challenge);
      if json_items(challenge.get("challenge"))
        .any(|battle| json_items(battle["monster"].get("desc")).any(has_v3_game_markup))
      {
        version = SNAPSHOT_V3;
      }
      if challenge_has_fractional_seconds(challenge) {
        version = version.max(SNAPSHOT_V2);
      }
      changed |= ChallengeV1Object::Mode.project(&mut value);
    } else if table.name == "HardChallenge" && column == "blings" {
      changed |= ChallengeV1Rule::Objects(ChallengeV1Object::Bling).project(&mut value);
    }
    changed |= replace_unsupported_export_images(&mut value);
    if changed {
      *raw = Value::String(serde_json::to_string(&value).map_err(|_| invalid_column())?);
    }
  }
  Ok(version)
}

/// 只遍历实际数组的元素，用于探测版本形状而不是验证字段类型。
/// @since Beta v0.14.2
fn json_items(value: Option<&Value>) -> impl Iterator<Item = &Value> {
  value.and_then(Value::as_array).into_iter().flatten()
}

/// 仅把对象中的真正省略作为新版信号；显式 null 与错误类型不视作省略。
/// @since Beta v0.14.2
fn missing_json_key(value: &Value, key: &str) -> bool {
  value.as_object().is_some_and(|fields| !fields.contains_key(key))
}

/// 旧写入器留下字面 `null`、`undefined`、默认数量 `1.0`，旧 UIGF 还允许空 ID 和空星级。
/// 只转换本机同步副本，不修改原 SQLite 行或外部快照。
/// @since Beta v0.14.2
fn normalize_legacy_wish_fields(row: &mut Map<String, Value>) {
  for field in ["itemId", "type", "rank"] {
    let text = row.get(field).and_then(Value::as_str);
    if text == Some("null") || (field != "type" && text == Some("")) {
      row.insert(field.into(), Value::Null);
    }
  }
  if row.get("name").is_some_and(missing_wish_name) {
    row.insert("name".into(), Value::String(String::new()));
  }
  if matches!(row.get("count").and_then(Value::as_str), Some("null" | "1.0")) {
    row.insert("count".into(), Value::String("1".into()));
  }
}

/// 缺名只有这三种已知形式；尤其不要吞掉其他文本或覆盖非空名称。
/// @since Beta v0.14.2
fn missing_wish_name(value: &Value) -> bool {
  value.is_null() || matches!(value.as_str(), Some("" | "undefined"))
}

/// 祈愿空值在接收库使用旧写入器的文本表示，供预检和原有 UIGF 导出直接读取。
/// @since Beta v0.14.2
fn wish_missing_text(table: &Table, column: &str) -> Option<&'static str> {
  match (table.name, column) {
    ("GachaRecords", "itemId") => Some(""),
    ("GachaRecords", "type" | "rank") => Some("null"),
    _ => None,
  }
}

/// 深渊的半场或怪物列表为空时用省略表示；保留缺少图片的怪物，以本地图补齐图标。
/// @since Beta v0.14.2
fn normalize_abyss_optional_details(value: &mut Value) -> bool {
  let Some(floors) = value.as_array_mut() else { return false };
  let mut changed = false;
  for floor in floors {
    let Some(levels) = floor.get_mut("levels").and_then(Value::as_array_mut) else { continue };
    for level in levels {
      let Some(level) = level.as_object_mut() else { continue };
      for field in ["upBattle", "downBattle"] {
        if level.get(field).is_some_and(Value::is_null) {
          level.remove(field);
          changed = true;
        } else if let Some(battle) = level.get_mut(field).and_then(Value::as_object_mut) {
          if battle.get("monsters").is_some_and(Value::is_null) {
            battle.remove("monsters");
            changed = true;
          } else {
            changed |= fill_missing_monster_icons(battle.get_mut("monsters"));
          }
        }
      }
    }
  }
  changed
}

/// 仅补已知历史怪物列表中缺失的图标键；不补造条目、不改现有图片。
/// @since Beta v0.14.2
fn fill_missing_monster_icons(value: Option<&mut Value>) -> bool {
  let Some(monsters) = value.and_then(Value::as_array_mut) else { return false };
  let mut changed = false;
  for monster in monsters.iter_mut().filter_map(Value::as_object_mut) {
    if !monster.contains_key("icon") {
      monster.insert("icon".into(), Value::String(IMAGE_PLACEHOLDER.into()));
      changed = true;
    }
  }
  changed
}

/// 胡桃允许角色不带图标；仅为本机同步副本中的角色补缺省图片字段。
/// @since Beta v0.14.2
fn fill_missing_combat_avatar_images(value: Option<&mut Value>) -> bool {
  let Some(avatars) = value.and_then(Value::as_array_mut) else { return false };
  let mut changed = false;
  for avatar in avatars.iter_mut().filter_map(Value::as_object_mut) {
    if !avatar.contains_key("image") {
      avatar.insert("image".into(), Value::String(IMAGE_PLACEHOLDER.into()));
      changed = true;
    }
  }
  changed
}

/// 投影已知旧回合字段，并探测需要 v3 的卡片省略与增益词条。
/// 日期只从有效的秒级时间戳按 UTC 换算。
/// @since Beta v0.14.2
fn normalize_legacy_combat_rounds(detail: &mut Map<String, Value>, version: &mut u64) -> bool {
  let legacy_rounds = detail
    .get("detail_stat")
    .and_then(|stat| stat.get("difficulty_id"))
    .and_then(Value::as_u64)
    .is_some_and(|difficulty| difficulty <= 4);
  let Some(rounds) = detail.get_mut("rounds_data").and_then(Value::as_array_mut) else {
    return false;
  };
  let mut changed = false;
  for round in rounds.iter_mut().filter_map(Value::as_object_mut) {
    if *version < SNAPSHOT_V3 && combat_round_needs_v3(round) {
      *version = SNAPSHOT_V3;
    }
    // 只有旧非月谕难度能补双缺标记，不能推断月谕成绩。
    if legacy_rounds && !round.contains_key("is_tarot") && !round.contains_key("tarot_serial_no") {
      round.insert("is_tarot".into(), Value::Bool(false));
      round.insert("tarot_serial_no".into(), Value::from(0));
      changed = true;
    }
    if let Some(timestamp) = round.get("finish_time").and_then(Value::as_u64)
      && timestamp <= 999_999_999_999_999
    {
      round.insert("finish_time".into(), Value::String(timestamp.to_string()));
      changed = true;
    }
    if !round.contains_key("finish_date_time")
      && let Some(date) = round.get("finish_time").and_then(combat_finish_date_utc)
    {
      round.insert("finish_date_time".into(), date);
      changed = true;
    }
    changed |= fill_missing_monster_icons(round.get_mut("enemies"));
    changed |= fill_missing_combat_avatar_images(round.get_mut("avatars"));
  }
  changed
}

/// 仅探测有新版读者的说明位置；不得在版本探测时删改文本或卡片。
/// @since Beta v0.14.2
fn combat_round_needs_v3(round: &Map<String, Value>) -> bool {
  let splendour = round.get("splendour_buff").unwrap_or(&Value::Null);
  has_v3_game_markup(&splendour["summary"]["desc"])
    || json_items(round.get("choice_cards")).any(|card| {
      missing_json_key(card, "desc")
        || missing_json_key(card, "is_enhanced")
        || has_v3_game_markup(&card["desc"])
    })
    || json_items(round.get("buffs"))
      .chain(json_items(splendour.get("buffs")))
      .flat_map(|buff| json_items(buff.get("level_effect")))
      .any(|effect| {
        effect.get("links").is_some()
          || has_v3_game_markup(&effect["name"])
          || has_v3_game_markup(&effect["desc"])
      })
}

/// 旧端可能不认识短颜色或词条；内容本身由正式快照规则验证。
/// @since Beta v0.14.2
fn has_v3_game_markup(value: &Value) -> bool {
  value.as_str().is_some_and(|text| {
    text.contains("{LINK#")
      || text
        .split("<color=#")
        .skip(1)
        .any(|suffix| suffix.split_once('>').is_some_and(|(hex, _)| matches!(hex.len(), 3 | 4)))
  })
}

/// 从剧诗实际完成时间生成 v1 日历表示；不能表示的时间不补日期。
/// @since Beta v0.14.2
fn combat_finish_date_utc(timestamp: &Value) -> Option<Value> {
  if !digits(timestamp, 15) {
    return None;
  }
  let date = DateTime::from_timestamp(timestamp.as_str()?.parse().ok()?, 0)?;
  if date.year() > 9999 {
    return None;
  }
  Some(serde_json::json!({
    "year": date.year(), "month": date.month(), "day": date.day(),
    "hour": date.hour(), "minute": date.minute(), "second": date.second(),
  }))
}

const OPTIONAL_COMBAT_STATS: [&str; 3] = ["coin_num", "avatar_bonus_num", "rent_cnt"];

/// 仅为旧非月谕难度补月谕计数；保留胡桃省略的三项统计，并使用 v3。
/// @since Beta v0.14.2
fn normalize_legacy_combat_stat(value: &mut Value, version: &mut u64) -> bool {
  let Some(stat) = value.as_object_mut() else { return false };
  if OPTIONAL_COMBAT_STATS.iter().any(|key| !stat.contains_key(*key)) {
    *version = (*version).max(SNAPSHOT_V3);
  }
  if !stat.contains_key("tarot_finished_cnt")
    && stat.get("difficulty_id").and_then(Value::as_u64).is_some_and(|difficulty| difficulty <= 4)
  {
    stat.insert("tarot_finished_cnt".into(), Value::from(0));
    return true;
  }
  false
}

const COMBAT_FIGHT_SUMMARIES: [&str; 4] =
  ["max_defeat_avatar", "max_damage_avatar", "max_take_damage_avatar", "total_coin_consumed"];

/// 延续整个缺省摘要的旧投影；已有摘要内省略图标时保留省略并使用 v3。
/// @since Beta v0.14.2
fn normalize_legacy_combat_fight(value: &mut Value, version: &mut u64) -> bool {
  let Some(fight) = value.as_object_mut() else { return false };
  let mut changed = false;
  for key in COMBAT_FIGHT_SUMMARIES {
    if let Some(summary) = fight.get(key) {
      if missing_json_key(summary, "avatar_icon") {
        *version = (*version).max(SNAPSHOT_V3);
      }
    } else {
      fight.insert(key.to_owned(), Value::Null);
      changed = true;
    }
  }
  // 当前最短用时面板对 null 与 [] 都展示“暂无数据”，v1 使用空列表。
  if fight.get("shortest_avatar_list").is_none_or(Value::is_null) {
    fight.insert("shortest_avatar_list".into(), Value::Array(Vec::new()));
    changed = true;
  } else if *version < SNAPSHOT_V3
    && json_items(fight.get("shortest_avatar_list")).any(|v| missing_json_key(v, "avatar_icon"))
  {
    *version = SNAPSHOT_V3;
  }
  changed
}

/// 旧危战队伍摘要可能用 JSON 数字存储 DPS，转为该数字的文本表示供 v1 接收。
/// 不猜测缺失值、不改动其他路径，也不将布尔值或对象视为成绩。
/// @since Beta v0.14.2
fn normalize_legacy_challenge_dps(challenge: &mut Map<String, Value>) -> bool {
  let Some(battles) = challenge.get_mut("challenge").and_then(Value::as_array_mut) else {
    return false;
  };
  let mut changed = false;
  for battle in battles {
    let Some(avatars) = battle.get_mut("best_avatar").and_then(Value::as_array_mut) else {
      continue;
    };
    for avatar in avatars {
      if let Some(dps @ Value::Number(_)) = avatar.get_mut("dps") {
        *dps = Value::String(dps.to_string());
        changed = true;
      }
    }
  }
  changed
}

/// 仅处理已选战绩 JSON 列中 v1 已知的图片键，未受信任的图片不进入快照。
/// @since Beta v0.14.2
fn replace_unsupported_export_images(value: &mut Value) -> bool {
  match value {
    Value::Array(items) => {
      let mut changed = false;
      for item in items {
        changed |= replace_unsupported_export_images(item);
      }
      changed
    }
    Value::Object(fields) => {
      let mut changed = false;
      for (key, value) in fields {
        if matches!(key.as_str(), "icon" | "image" | "side_icon" | "avatar_icon") {
          if (value.is_string() || value.is_null()) && !safe_image(value) {
            *value = Value::String(IMAGE_PLACEHOLDER.into());
            changed = true;
          }
        } else {
          changed |= replace_unsupported_export_images(value);
        }
      }
      changed
    }
    _ => false,
  }
}

/// 已验证快照的四表记录，与 TABLES 顺序一致。
/// @since Beta v0.14.2
type Records = Vec<Vec<Map<String, Value>>>;

/// 检查对象必需字段及可选字段，拒绝其他字段。
/// @since Beta v0.14.2
fn object<'a>(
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
fn number(value: &Value, max: i64) -> bool {
  let max = max.min(MAX_SAFE_INTEGER) as f64;
  value.as_f64().is_some_and(|n| n.fract() == 0.0 && (0.0..=max).contains(&n))
}

/// 检查非空 ASCII 十进制标识符，不进行数值转换。
/// @since Beta v0.14.2
fn digits(value: &Value, max_len: usize) -> bool {
  value
    .as_str()
    .is_some_and(|s| !s.is_empty() && s.len() <= max_len && s.bytes().all(|b| b.is_ascii_digit()))
}

/// 解析已存储的日期文本，不指定时区。
/// @since Beta v0.14.2
fn parse_wall_clock(value: &Value) -> Option<chrono::NaiveDateTime> {
  let text = value.as_str().filter(|text| text.len() == 19)?;
  chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").ok()
}

/// 检查格式化后的实际日期。
/// @since Beta v0.14.2
fn date(value: &Value) -> bool {
  parse_wall_clock(value).is_some()
}

/// 只接受危战写入器的 UTC 毫秒格式；拒绝语义不明的时间、别名和闰秒。
/// @since Beta v0.14.2
fn challenge_utc_time(value: &Value) -> Option<DateTime<FixedOffset>> {
  let text = value.as_str().filter(|text| text.len() == 24 && text.ends_with('Z'))?;
  let time = DateTime::parse_from_rfc3339(text).ok()?;
  (time.nanosecond() < 1_000_000_000 && time.to_rfc3339_opts(SecondsFormat::Millis, true) == text)
    .then_some(time)
}

/// 旧裸时间仍可收录；仅 v3 危战允许同一条记录的两端使用准确的 UTC 时间。
/// @since Beta v0.14.2
fn validate_period(
  table: &Table,
  row: &Map<String, Value>,
  version: u64,
) -> Result<(), RecordIssue> {
  let start = &row["startTime"];
  let end = &row["endTime"];
  const REASON: &str = "日期时间格式不受支持";
  if table.name == "HardChallenge" && version == SNAPSHOT_V3 && !(date(start) && date(end)) {
    let start = challenge_utc_time(start).ok_or(("startTime", REASON))?;
    let end = challenge_utc_time(end).ok_or(("endTime", REASON))?;
    return if start < end {
      Ok(())
    } else {
      Err(("endTime", "期次结束时间须晚于开始时间").into())
    };
  }
  for field in ["startTime", "endTime"] {
    if !date(&row[field]) {
      return Err((field, REASON).into());
    }
  }
  Ok(())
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
fn safe_text(value: &Value) -> bool {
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
fn safe_image(value: &Value) -> bool {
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
fn array(value: &Value, validate: impl FnMut(&Value) -> bool) -> bool {
  value.as_array().is_some_and(|a| a.len() <= MAX_ARRAY && a.iter().all(validate))
}

/// 检查对象中多个非负数字字段。
/// @since Beta v0.14.2
fn numbers(obj: &Map<String, Value>, keys: &[&str], max: i64) -> bool {
  keys.iter().all(|key| obj.get(*key).is_some_and(|value| number(value, max)))
}

/// v3 才允许字段缺失；所有版本中，已出现的值必须通过原有约束。
/// @since Beta v0.14.2
fn v3_optional_field(
  value: Option<&Value>,
  version: u64,
  validate: impl FnOnce(&Value) -> bool,
) -> bool {
  value.map_or(version == SNAPSHOT_V3, validate)
}

const ABYSS_RANK_FIELDS: [&str; 6] = [
  "revealRank",
  "defeatRank",
  "damageRank",
  "takeDamageRank",
  "normalSkillRank",
  "energySkillRank",
];

/// 验证深渊排行中的角色；仅在 v3 兼容没有上报星级的排行。
/// @since Beta v0.14.2
fn abyss_rank(value: &Value, version: u64) -> bool {
  let Some(o) = object(value, &["id", "value"], &["star"]) else {
    return false;
  };
  numbers(o, &["id", "value"], 1_000_000_000)
    && v3_optional_field(o.get("star"), version, |v| number(v, 5))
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
fn abyss_floor(value: &Value) -> bool {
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

/// v2 保留危战 v1 的对象形状；只有用时的数值规则随快照版本变化。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
enum ChallengeV1Object {
  Mode,
  Best,
  Encounter,
  Team,
  Avatar,
  Monster,
  Tag,
  Bling,
}

/// 危战字段值格式；数组上限、文本和图片沿用 v1 的边界。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
enum ChallengeV1Rule {
  Integer(i64),
  ElapsedSeconds,
  Text,
  MonsterTagType,
  Image,
  Boolean,
  Object(ChallengeV1Object),
  NullableObject(ChallengeV1Object),
  Objects(ChallengeV1Object),
  Texts,
}

/// 可对外显示的固定理由。只有协议上下限可作为数字输出，不能含原始值。
/// @since Beta v0.14.2
enum ChallengeV1Reason {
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

impl fmt::Display for ChallengeV1Reason {
  /// 只渲染协议约束，不格式化不可信输入。
  /// @since Beta v0.14.2
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Missing => f.write_str("缺少必要字段"),
      Self::Extra => f.write_str("含 v1 未知字段，未显示其名称"),
      Self::Object => f.write_str("须为对象"),
      Self::Array => f.write_str("须为数组"),
      Self::ArrayLimit => write!(f, "数组超过 {MAX_ARRAY} 项上限"),
      Self::Integer(max) => write!(f, "须为 0 到 {max} 的整数"),
      Self::ElapsedSeconds => write!(f, "须为 0 到 {MAX_CHALLENGE_SECONDS} 的有限秒数"),
      Self::String => f.write_str("须为文本"),
      Self::TextPolicy => f.write_str("文本标记、字符或长度不受支持"),
      Self::ImagePolicy => f.write_str("图片路径不符合 v1 白名单"),
      Self::Boolean => f.write_str("须为布尔值"),
    }
  }
}

/// 只携带固定路径、固定理由和值类别；不存储记录内容、实际索引或未知键。
/// @since Beta v0.14.2
struct ChallengeV1Issue {
  path: String,
  reason: ChallengeV1Reason,
  observed: &'static str,
}

impl ChallengeV1Issue {
  /// 把原始值仅映射为安全类型标签。
  /// @since Beta v0.14.2
  fn at_value(reason: ChallengeV1Reason, value: &Value) -> Self {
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

/// 只有最佳及单场用时含有效小数时才需要 v2；其他字段仍按原规则验证。
/// @since Beta v0.14.2
fn challenge_has_fractional_seconds(mode: &Map<String, Value>) -> bool {
  let fractional = |entry: &Value| {
    entry
      .get("second")
      .and_then(challenge_elapsed_seconds)
      .is_some_and(|second| second.fract() != 0.0)
  };
  mode.get("best").is_some_and(fractional)
    || mode
      .get("challenge")
      .and_then(Value::as_array)
      .is_some_and(|rows| rows.iter().any(fractional))
}

impl ChallengeV1Object {
  /// 危战对象字段和规则只在此声明一次，保持 v1 的既有取值范围。
  /// @since Beta v0.14.2
  fn fields(self) -> &'static [(&'static str, ChallengeV1Rule)] {
    use ChallengeV1Rule::{
      Boolean, ElapsedSeconds, Image, Integer, NullableObject, Object, Objects, Text, Texts,
    };
    match self {
      Self::Mode => &[
        ("best", NullableObject(Self::Best)),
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
        ("dps", Text),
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
      Self::Tag => &[("type", ChallengeV1Rule::MonsterTagType), ("desc", Text)],
      Self::Bling => &[
        ("avatar_id", Integer(1_000_000_000)),
        ("name", Text),
        ("element", Text),
        ("image", Image),
        ("side_icon", Image),
        ("rarity", Integer(5)),
        ("is_plus", Boolean),
      ],
    }
  }

  /// 只在本机副本中投影 v1 字段及已知等价编码，保留业务值和数组顺序。
  /// @since Beta v0.14.2
  fn project(self, value: &mut Value) -> bool {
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
  fn validate(self, value: &Value, version: u64) -> Result<(), ChallengeV1Issue> {
    let object = value
      .as_object()
      .ok_or_else(|| ChallengeV1Issue::at_value(ChallengeV1Reason::Object, value))?;
    let fields = self.fields();
    if let Some(&(field, _)) = fields.iter().find(|(name, _)| !object.contains_key(*name)) {
      return Err(
        ChallengeV1Issue {
          path: String::new(),
          reason: ChallengeV1Reason::Missing,
          observed: "缺失",
        }
        .in_field(field),
      );
    }
    if object.len() != fields.len() {
      return Err(ChallengeV1Issue::at_value(ChallengeV1Reason::Extra, value));
    }
    for &(field, rule) in fields {
      rule.validate(&object[field], version).map_err(|issue| issue.in_field(field))?;
    }
    Ok(())
  }
}

impl ChallengeV1Rule {
  /// 按同一个字段规则投影已知子对象，保持数组长度和顺序。
  /// @since Beta v0.14.2
  fn project(self, value: &mut Value) -> bool {
    match self {
      Self::Object(shape) | Self::NullableObject(shape) => shape.project(value),
      Self::Objects(shape) => value.as_array_mut().is_some_and(|items| {
        let mut changed = false;
        for item in items {
          changed |= shape.project(item);
        }
        changed
      }),
      Self::MonsterTagType => {
        let Value::Number(number) = value else { return false };
        // 界面把类型插入 `buff-${type}`：1 和 1.0 都是 buff-1，-0.0 是 buff-0。
        // 安全范围内的整数用整数文本；其他数字直接序列化，不取整或经浮点改写大整数。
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
    validate_item: impl Fn(&Value) -> Result<(), ChallengeV1Issue>,
  ) -> Result<(), ChallengeV1Issue> {
    let items = value
      .as_array()
      .ok_or_else(|| ChallengeV1Issue::at_value(ChallengeV1Reason::Array, value))?;
    if items.len() > MAX_ARRAY {
      return Err(ChallengeV1Issue::at_value(ChallengeV1Reason::ArrayLimit, value));
    }
    for item in items {
      validate_item(item).map_err(ChallengeV1Issue::in_item)?;
    }
    Ok(())
  }

  /// 保留 v1 整秒规则；v3 的词条和短颜色仅用于怪物说明。
  /// @since Beta v0.14.2
  fn validate(self, value: &Value, version: u64) -> Result<(), ChallengeV1Issue> {
    use ChallengeV1Reason as Reason;
    let reason = match self {
      Self::Integer(max) if !number(value, max) => Reason::Integer(max),
      Self::ElapsedSeconds if version == SNAPSHOT_V1 && !number(value, MAX_CHALLENGE_SECONDS) => {
        Reason::Integer(MAX_CHALLENGE_SECONDS)
      }
      Self::ElapsedSeconds if challenge_elapsed_seconds(value).is_none() => Reason::ElapsedSeconds,
      Self::Text | Self::MonsterTagType | Self::Image if !value.is_string() => Reason::String,
      Self::Text | Self::MonsterTagType if !safe_text(value) => Reason::TextPolicy,
      Self::Image if !safe_image(value) => Reason::ImagePolicy,
      Self::Boolean if !value.is_boolean() => Reason::Boolean,
      Self::NullableObject(_) if value.is_null() => return Ok(()),
      Self::Object(shape) | Self::NullableObject(shape) => return shape.validate(value, version),
      Self::Objects(shape) => {
        return Self::validate_array(value, |item| shape.validate(item, version));
      }
      Self::Texts => {
        return Self::validate_array(value, |item| {
          if version != SNAPSHOT_V3 || !item.is_string() {
            Self::Text.validate(item, version)
          } else if marked_game_text(item, true) {
            Ok(())
          } else {
            Err(ChallengeV1Issue::at_value(Reason::TextPolicy, item))
          }
        });
      }
      _ => return Ok(()),
    };
    Err(ChallengeV1Issue::at_value(reason, value))
  }
}

/// 验证剧诗统计数据；只有 v3 兼容胡桃可省略的三项计数。
/// @since Beta v0.14.2
fn combat_stat(value: &Value, version: u64) -> bool {
  let Some(o) = object(
    value,
    &[
      "difficulty_id",
      "max_round_id",
      "heraldry",
      "get_medal_round_list",
      "medal_num",
      "tarot_finished_cnt",
    ],
    &OPTIONAL_COMBAT_STATS,
  ) else {
    return false;
  };
  number(&o["difficulty_id"], 5)
    && numbers(o, &["max_round_id", "heraldry", "medal_num", "tarot_finished_cnt"], 1_000_000)
    && OPTIONAL_COMBAT_STATS
      .iter()
      .all(|key| v3_optional_field(o.get(*key), version, |v| number(v, 1_000_000)))
    && array(&o["get_medal_round_list"], |v| number(v, 1))
}

/// 验证剧诗角色。
/// @since Beta v0.14.2
fn combat_avatar(value: &Value) -> bool {
  let Some(o) = object(
    value,
    &["avatar_id", "avatar_type", "name", "element", "image", "level", "rarity"],
    &[],
  ) else {
    return false;
  };
  number(&o["avatar_id"], 1_000_000_000)
    && number(&o["avatar_type"], 3)
    && safe_text(&o["name"])
    && safe_text(&o["element"])
    && safe_image(&o["image"])
    && number(&o["level"], 1_000)
    && number(&o["rarity"], 5)
}

/// 验证剧诗角色统计摘要；v3 可省略图标但不能跨过图片白名单。
/// @since Beta v0.14.2
fn combat_avatar_mini(value: &Value, version: u64) -> bool {
  let Some(o) = object(value, &["avatar_id", "value"], &["rarity", "avatar_icon"]) else {
    return false;
  };
  number(&o["avatar_id"], 1_000_000_000)
    && v3_optional_field(o.get("avatar_icon"), version, safe_image)
    && (safe_text(&o["value"]) || number(&o["value"], 1_000_000_000))
    && o.get("rarity").is_none_or(|v| number(v, 5))
}

/// 验证可能为空的角色统计摘要。
/// @since Beta v0.14.2
fn combat_avatar_or_null(value: &Value, version: u64) -> bool {
  value.is_null() || combat_avatar_mini(value, version)
}

/// 验证剧诗战斗统计。
/// @since Beta v0.14.2
fn combat_fight(value: &Value, version: u64) -> bool {
  let Some(o) = object(
    value,
    &[
      "max_defeat_avatar",
      "max_damage_avatar",
      "max_take_damage_avatar",
      "total_coin_consumed",
      "shortest_avatar_list",
      "total_use_time",
      "is_show_battle_stats",
    ],
    &[],
  ) else {
    return false;
  };
  COMBAT_FIGHT_SUMMARIES.iter().all(|key| combat_avatar_or_null(&o[*key], version))
    && array(&o["shortest_avatar_list"], |v| combat_avatar_mini(v, version))
    && number(&o["total_use_time"], 1_000_000)
    && o["is_show_battle_stats"].is_boolean()
}

/// 验证剧诗卡片；v3 允许省略描述和加强标记，不允许改用 null 或其他类型。
/// @since Beta v0.14.2
fn combat_card(value: &Value, version: u64) -> bool {
  let Some(o) = object(value, &["icon", "name", "id"], &["desc", "is_enhanced"]) else {
    return false;
  };
  safe_image(&o["icon"])
    && safe_text(&o["name"])
    && v3_optional_field(o.get("desc"), version, |v| combat_display_text(v, version))
    && v3_optional_field(o.get("is_enhanced"), version, Value::is_boolean)
    && number(&o["id"], 1_000_000_000)
}

/// 验证剧诗增益效果及官方游戏内词条元数据；词条不是可导航 URL。
/// @since Beta v0.14.2
fn combat_effect(value: &Value, version: u64) -> bool {
  let Some(o) = object(value, &["icon", "name", "desc"], &["links"]) else {
    return false;
  };
  safe_image(&o["icon"])
    && combat_display_text(&o["name"], version)
    && marked_game_text(&o["desc"], version == SNAPSHOT_V3)
    && o.get("links").is_none_or(combat_effect_links)
}

/// 验证有界的数字词条字典；只保存 ID、名称和纯游戏文本，不接受外部链接字段。
/// @since Beta v0.14.2
fn combat_effect_links(value: &Value) -> bool {
  let Some(links) = value.as_object() else { return false };
  links.len() <= MAX_ARRAY
    && links.iter().all(|(key, value)| {
      let Some(link) = object(value, &["id", "name", "desc"], &[]) else { return false };
      !key.is_empty()
        && key.len() <= 20
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && number(&link["id"], 1_000_000_000)
        && safe_text(&link["name"])
        && safe_text(&link["desc"])
    })
}

/// v3 新增已知展示位置的词条，旧版仍用原文本检查。
/// @since Beta v0.14.2
fn combat_display_text(value: &Value, version: u64) -> bool {
  if version == SNAPSHOT_V3 { marked_game_text(value, true) } else { safe_text(value) }
}

/// 仅允许成对的游戏词条；其余字符按颜色规则检查，SQL 值由写入器参数绑定。
/// @since Beta v0.14.2
fn marked_game_text(value: &Value, short_colors: bool) -> bool {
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

/// 验证剧诗增益。
/// @since Beta v0.14.2
fn combat_buff(value: &Value, version: u64) -> bool {
  let Some(o) = object(value, &["name", "icon", "level", "level_effect"], &[]) else {
    return false;
  };
  safe_text(&o["name"])
    && safe_image(&o["icon"])
    && number(&o["level"], 1_000)
    && array(&o["level_effect"], |effect| combat_effect(effect, version))
}

/// 验证剧诗总体增益。
/// @since Beta v0.14.2
fn combat_splendour(value: &Value, version: u64) -> bool {
  let Some(o) = object(value, &["summary", "buffs"], &[]) else {
    return false;
  };
  let Some(summary) = object(&o["summary"], &["total_level", "desc"], &[]) else {
    return false;
  };
  number(&summary["total_level"], 1_000)
    && combat_display_text(&summary["desc"], version)
    && array(&o["buffs"], |buff| combat_buff(buff, version))
}

/// 验证剧诗敌人。
/// @since Beta v0.14.2
fn combat_enemy(value: &Value) -> bool {
  let Some(o) = object(value, &["name", "icon", "level"], &[]) else {
    return false;
  };
  safe_text(&o["name"]) && safe_image(&o["icon"]) && number(&o["level"], 1_000)
}

/// 验证游戏日期结构。
/// @since Beta v0.14.2
fn game_date(value: &Value) -> bool {
  let Some(o) = object(value, &["year", "month", "day", "hour", "minute", "second"], &[]) else {
    return false;
  };
  numbers(o, &["year"], 9999)
    && number(&o["month"], 12)
    && number(&o["day"], 31)
    && number(&o["hour"], 23)
    && number(&o["minute"], 59)
    && number(&o["second"], 59)
}

/// 验证剧诗每一幕；非月谕回合保留官方 -1 序号哨兵，不接受其他负数。
/// @since Beta v0.14.2
fn combat_round(value: &Value, version: u64) -> bool {
  let Some(o) = object(
    value,
    &[
      "avatars",
      "choice_cards",
      "buffs",
      "is_get_medal",
      "round_id",
      "finish_time",
      "finish_date_time",
      "enemies",
      "splendour_buff",
      "is_tarot",
      "tarot_serial_no",
    ],
    &[],
  ) else {
    return false;
  };
  array(&o["avatars"], combat_avatar)
    && array(&o["choice_cards"], |v| combat_card(v, version))
    && array(&o["buffs"], |buff| combat_buff(buff, version))
    && o["is_get_medal"].is_boolean()
    && number(&o["round_id"], 1_000)
    && digits(&o["finish_time"], 15)
    && game_date(&o["finish_date_time"])
    && array(&o["enemies"], combat_enemy)
    && combat_splendour(&o["splendour_buff"], version)
    && o["is_tarot"].is_boolean()
    && (number(&o["tarot_serial_no"], 1_000)
      || (o["is_tarot"].as_bool() == Some(false) && o["tarot_serial_no"].as_i64() == Some(-1)))
}

/// 验证剧诗详情；暂不接受任何外部阵容链接。
/// @since Beta v0.14.2
fn combat_detail(value: &Value, version: u64) -> bool {
  let Some(o) = object(
    value,
    &["rounds_data", "detail_stat", "lineup_link", "backup_avatars", "fight_statisic"],
    &[],
  ) else {
    return false;
  };
  array(&o["rounds_data"], |v| combat_round(v, version))
    && combat_stat(&o["detail_stat"], version)
    && o["lineup_link"].as_str() == Some("")
    && array(&o["backup_avatars"], combat_avatar)
    && combat_fight(&o["fight_statisic"], version)
}

/// 只用白名单字段、固定理由和值类型定位错误，不携带原始键、值或解析器错误。
/// @since Beta v0.14.2
enum RecordIssue {
  Field { field: &'static str, reason: &'static str },
  Challenge { field: &'static str, issue: ChallengeV1Issue },
  Limit,
  UnsupportedLineup,
}

impl From<(&'static str, &'static str)> for RecordIssue {
  /// 保留其他三表既有的字段级错误格式。
  /// @since Beta v0.14.2
  fn from((field, reason): (&'static str, &'static str)) -> Self {
    Self::Field { field, reason }
  }
}

impl RecordIssue {
  /// 格式化固定协议名和可共享的失败理由；不回显数据库、连接或记录数据。
  /// @since Beta v0.14.2
  fn message(self, table: &Table) -> String {
    match self {
      Self::Field { field, reason } => {
        format!("SYNC_INVALID：{}.{field}（{reason}）；未更改数据库", table.name)
      }
      Self::Challenge { field, issue } => format!(
        "SYNC_INVALID：{}.{field}{}（{}；实际类型：{}）；未更改数据库",
        table.name, issue.path, issue.reason, issue.observed,
      ),
      Self::Limit => LIMIT.into(),
      Self::UnsupportedLineup => UNSUPPORTED_LINEUP.into(),
    }
  }
}

/// 内嵌 JSON 是数据库列中的文本，解析出的节点仍计入同一快照预算。
/// @since Beta v0.14.2
fn parse_snapshot_field(
  row: &Map<String, Value>,
  field: &'static str,
  budget: &mut DecodeBudget,
) -> Result<Value, RecordIssue> {
  let text = row[field].as_str().ok_or((field, "不是有效的 JSON"))?;
  parse_bounded_json(text, MAX_FIELD_BYTES, JsonShape::Nested, budget).map_err(|error| {
    if error == LIMIT { RecordIssue::Limit } else { (field, "不是有效的 JSON").into() }
  })
}

/// 验证内嵌 JSON，并区分无法解析与结构不兼容。
/// @since Beta v0.14.2
fn validate_json_field(
  row: &Map<String, Value>,
  field: &'static str,
  budget: &mut DecodeBudget,
  validate: impl FnOnce(&Value) -> bool,
) -> Result<(), RecordIssue> {
  let value = parse_snapshot_field(row, field, budget)?;
  if !validate(&value) {
    return Err((field, "JSON 详情的结构或字段值不受支持").into());
  }
  Ok(())
}

/// 按快照版本验证危战 JSON，并报告已知子字段路径。
/// @since Beta v0.14.2
fn validate_challenge_json_field(
  row: &Map<String, Value>,
  field: &'static str,
  rule: ChallengeV1Rule,
  version: u64,
  budget: &mut DecodeBudget,
) -> Result<(), RecordIssue> {
  let value = parse_snapshot_field(row, field, budget)?;
  rule.validate(&value, version).map_err(|issue| RecordIssue::Challenge { field, issue })
}

/// 解析存放在 SQLite TEXT 列中的 JSON；不改写存储文本。
/// @since Beta v0.14.2
fn parse_nested(value: &Value) -> Option<Value> {
  value.as_str().and_then(|s| parse_json(s, MAX_FIELD_BYTES).ok())
}

/// 按客户端 JSON 数字和对象语义比较；数组顺序仍表示业务数据。
/// @since Beta v0.14.2
fn same_json(left: &Value, right: &Value) -> bool {
  match (left, right) {
    (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
    (Value::Array(a), Value::Array(b)) => {
      a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json(a, b))
    }
    (Value::Object(a), Value::Object(b)) => {
      a.len() == b.len() && a.iter().all(|(key, a)| b.get(key).is_some_and(|b| same_json(a, b)))
    }
    _ => left == right,
  }
}

/// 相同通关时刻的原有日期与 UTC 派生日期等价；只在比较副本上对齐表示。
/// @since Beta v0.14.2
fn align_derived_combat_finish_dates(local: &mut Value, incoming: &Value) {
  let (Some(local_rounds), Some(incoming_rounds)) = (
    local.get_mut("rounds_data").and_then(Value::as_array_mut),
    incoming.get("rounds_data").and_then(Value::as_array),
  ) else {
    return;
  };
  for (local, incoming) in local_rounds.iter_mut().zip(incoming_rounds) {
    let (Some(time), Some(local_date), Some(incoming_date)) =
      (local.get("finish_time"), local.get("finish_date_time"), incoming.get("finish_date_time"))
    else {
      continue;
    };
    if local_date != incoming_date
      && incoming.get("finish_time") == Some(time)
      && game_date(local_date)
      && game_date(incoming_date)
      && combat_finish_date_utc(time)
        .is_some_and(|utc| same_json(local_date, &utc) || same_json(incoming_date, &utc))
    {
      local["finish_date_time"].clone_from(incoming_date);
    }
  }
}

/// 比较投影中的字段；忽略不传输的外链和已知不改变业务值的储存差异。
/// @since Beta v0.14.2
fn same_projected_field(table: &Table, column: &Column, a: &Value, b: &Value) -> bool {
  a == b
    || (table.name == "GachaRecords"
      && column.name == "name"
      && missing_wish_name(a)
      && missing_wish_name(b))
    || (table.name == "SpiralAbyss"
      && column.name == "skippedFloor"
      && no_skipped_floor(a)
      && no_skipped_floor(b))
    || (column.kind == Kind::Json
      && parse_nested(a).zip(parse_nested(b)).is_some_and(|(mut a, mut b)| {
        if table.name == "RoleCombat" && column.name == "detail" {
          // 阵容外链不在同步范围内，本机已有外链不构成业务冲突。
          for value in [&mut a, &mut b] {
            if let Some(detail) = value.as_object_mut() {
              detail.remove("lineup_link");
            }
          }
          align_derived_combat_finish_dates(&mut a, &b);
        }
        same_json(&a, &b)
      }))
}

/// 检查期次两端是否都发生同一合理幅度的本地时钟平移。不推断来源时区或绝对时间。
/// @since Beta v0.14.2
fn compatible_challenge_period_shift(
  local: &Map<String, Value>,
  remote: &Map<String, Value>,
) -> bool {
  if local["startTime"] == remote["startTime"] || local["endTime"] == remote["endTime"] {
    return false;
  }
  let read = |row: &Map<String, Value>| {
    Some((parse_wall_clock(&row["startTime"])?, parse_wall_clock(&row["endTime"])?))
  };
  let Some(((start, end), (other_start, other_end))) = read(local).zip(read(remote)) else {
    return false;
  };
  if start >= end
    || other_start >= other_end
    || [start, end, other_start, other_end].iter().any(|time| time.nanosecond() != 0)
  {
    return false;
  }
  let start_shift = other_start - start;
  let seconds = start_shift.num_seconds();
  // 仅消除整刻钟的等量偏移，边界覆盖 UTC−12 和 UTC+14 之间的差异。
  seconds != 0
    && seconds % (15 * 60) == 0
    && seconds.abs() <= 26 * 60 * 60
    && start_shift == other_end - end
}

/// 同一比较结果用于判定和解释冲突；只有无业务差异的危战才忽略期次时钟平移。
/// @since Beta v0.14.2
fn business_differences(
  table: &Table,
  projection: &SchemaProjection,
  existing: &Map<String, Value>,
  incoming: &Map<String, Value>,
  include_details: bool,
) -> Vec<&'static Column> {
  let limit = if include_details { table.columns.len() } else { 1 };
  let differing = |left: &Map<String, Value>, limit| {
    table
      .columns
      .iter()
      .filter(|c| c.name != "updated" && !projection.missing.contains(&c.name))
      .filter(|c| !same_projected_field(table, c, &left[c.name], &incoming[c.name]))
      .take(limit)
      .collect::<Vec<_>>()
  };
  let raw = differing(existing, limit);
  if raw.is_empty() {
    return raw;
  }
  // 与发布相同的旧值规范仅在内存中进行；不可规范的本机行仍保留为冲突。
  let mut local = existing.clone();
  if normalize_export_record(table, &mut local).is_err() {
    return raw;
  }
  let shifted =
    table.name == "HardChallenge" && compatible_challenge_period_shift(&local, incoming);
  // 候选平移必须检查全部剩余业务字段，不能因为明细已满就把真实差异略过。
  let mut fields = differing(&local, if shifted { table.columns.len() } else { limit });
  if shifted && fields.iter().all(|column| matches!(column.name, "startTime" | "endTime")) {
    fields.clear();
  }
  fields.truncate(limit);
  fields
}

/// 祈愿名称仅接受随应用附带的词条，不把备份里任意的名称文本转交给 WebView。
/// @since Beta v0.14.2
fn is_catalog_wish_name(name: &str) -> bool {
  /// 应用图鉴中用于冲突展示的唯一字段。
  /// @since Beta v0.14.2
  #[derive(serde::Deserialize)]
  struct WikiName {
    name: String,
  }
  static NAMES: std::sync::LazyLock<HashSet<String>> = std::sync::LazyLock::new(|| {
    [
      include_str!("../../../src/data/app/character.json"),
      include_str!("../../../src/data/app/weapon.json"),
    ]
    .into_iter()
    .flat_map(|json| serde_json::from_str::<Vec<WikiName>>(json).unwrap_or_default())
    .map(|entry| entry.name)
    .collect()
  });
  name.len() <= MAX_CONFLICT_NAME_BYTES && NAMES.contains(name)
}

/// 将明确许可且形状受限的业务标量投影到 IPC；本机旧数据同样不能跳过此约束。
/// @since Beta v0.14.2
fn conflict_value(table: &Table, column: &Column, value: &Value) -> Option<SyncConflictValue> {
  use SyncConflictValue::{Boolean, Integer, Text, Unset};
  let text = || value.as_str().map(|s| Text(s.to_owned()));
  let bounded_int = |max| value.as_i64().filter(|n| (0..=max).contains(n)).map(Integer);
  match (table.name, column.name) {
    ("GachaRecords", "uid") if digits(value, 20) => text(),
    ("GachaRecords", "gachaType" | "uigfType" | "count") if digits(value, 12) => text(),
    ("GachaRecords", "itemId") if digits(value, 16) => text(),
    ("GachaRecords", "name") if value.as_str().is_some_and(is_catalog_wish_name) => text(),
    ("GachaRecords", "type") if matches!(value.as_str(), Some("角色" | "武器")) => text(),
    ("GachaRecords", "rank") if matches!(value.as_str(), Some("3" | "4" | "5")) => text(),
    ("HardChallenge", "startTime" | "endTime") if challenge_utc_time(value).is_some() => text(),
    ("GachaRecords", "time") | (_, "startTime" | "endTime") if date(value) => text(),
    ("SpiralAbyss", "totalBattleTimes" | "totalWinTimes") => bounded_int(1_000_000),
    ("SpiralAbyss", "totalStar") => bounded_int(1_000),
    ("SpiralAbyss", "maxFloor" | "skippedFloor")
      if value.as_str().is_some_and(|s| {
        s.is_empty()
          || (s.len() <= 8
            && s
              .split('-')
              .all(|p| !p.is_empty() && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit())))
      }) =>
    {
      text()
    }
    ("SpiralAbyss", "isUnlock") | ("RoleCombat", "hasData" | "hasDetailData") => {
      match value.as_i64() {
        Some(0) => Some(Boolean(false)),
        Some(1) => Some(Boolean(true)),
        _ => None,
      }
    }
    ("GachaRecords", "itemId" | "type" | "rank") | ("SpiralAbyss", "skippedFloor")
      if value.is_null()
        || wish_missing_text(table, column.name)
          .is_some_and(|missing| value.as_str() == Some(missing)) =>
    {
      Some(Unset)
    }
    _ => None,
  }
}

/// 标识信息来自已通过 v1 校验的快照，差异值仅限白名单标量；不能用明细重建原记录。
/// @since Beta v0.14.2
fn conflict_detail(
  table: &Table,
  fields: &[&Column],
  existing: &Map<String, Value>,
  incoming: &Map<String, Value>,
) -> SyncConflictDetail {
  let is_wish = table.name == "GachaRecords";
  let changes = fields
    .iter()
    .map(|field| SyncConflictChange {
      field: field.name,
      values: conflict_value(table, field, &existing[field.name])
        .zip(conflict_value(table, field, &incoming[field.name]))
        .map(|(local, snapshot)| SyncConflictValues { local, snapshot }),
    })
    .collect();
  SyncConflictDetail {
    table: table.name,
    uid: incoming["uid"].as_str().unwrap().to_owned(),
    id: if is_wish {
      incoming["id"].as_str().unwrap().to_owned()
    } else {
      incoming["id"].as_i64().unwrap().to_string()
    },
    time: incoming[if is_wish { "time" } else { "startTime" }].as_str().unwrap().to_owned(),
    end_time: incoming.get("endTime").and_then(Value::as_str).map(str::to_owned),
    changes,
  }
}

/// 验证四表行的完整结构、范围与所有可渲染字段；只返回首个失败的安全定位信息。
/// @since Beta v0.14.2
fn validate_record(
  table: &Table,
  row: &Map<String, Value>,
  version: u64,
  budget: &mut DecodeBudget,
) -> Result<(), RecordIssue> {
  let check = |valid, field, reason| {
    if valid { Ok(()) } else { Err(RecordIssue::from((field, reason))) }
  };
  for c in table.columns {
    let value = row.get(c.name).ok_or((c.name, "缺少字段"))?;
    if value.is_null() && c.nullable {
      continue;
    }
    let valid = match c.kind {
      Kind::Text | Kind::Json => value.as_str().is_some_and(|s| s.len() <= MAX_FIELD_BYTES),
      Kind::Integer => value.as_i64().is_some_and(|n| (0..=MAX_SAFE_INTEGER).contains(&n)),
      Kind::Boolean => matches!(value.as_i64(), Some(0 | 1)),
    };
    check(valid, c.name, "字段类型或范围不受支持")?;
  }
  check(row.len() == table.columns.len(), "记录", "包含未知字段")?;
  check(digits(&row["uid"], 20), "uid", "游戏 UID 格式不受支持")?;
  check(date(&row["updated"]), "updated", "日期时间格式不受支持")?;
  if table.name == "GachaRecords" {
    for (field, max) in [("id", 32), ("gachaType", 12), ("uigfType", 12), ("count", 12)] {
      check(digits(&row[field], max), field, "数字文本格式不受支持")?;
    }
    check(date(&row["time"]), "time", "日期时间格式不受支持")?;
    check(row["itemId"].is_null() || digits(&row["itemId"], 16), "itemId", "道具 ID 格式不受支持")?;
    check(safe_text(&row["name"]), "name", "文本格式不受支持")?;
    check(row["type"].is_null() || safe_text(&row["type"]), "type", "文本格式不受支持")?;
    return check(
      row["rank"].is_null() || matches!(row["rank"].as_str(), Some("3" | "4" | "5")),
      "rank",
      "星级不受支持",
    );
  }
  check(number(&row["id"], 1_000_000_000), "id", "期次编号不受支持")?;
  validate_period(table, row, version)?;
  match table.name {
    "SpiralAbyss" => {
      for (field, max) in
        [("totalBattleTimes", 1_000_000), ("totalWinTimes", 1_000_000), ("totalStar", 1_000)]
      {
        check(number(&row[field], max), field, "数值范围不受支持")?;
      }
      check(safe_text(&row["maxFloor"]), "maxFloor", "文本格式不受支持")?;
      check(
        row["skippedFloor"].is_null() || safe_text(&row["skippedFloor"]),
        "skippedFloor",
        "文本格式不受支持",
      )?;
      for field in ABYSS_RANK_FIELDS {
        validate_json_field(row, field, budget, |v| array(v, |rank| abyss_rank(rank, version)))?;
      }
      validate_json_field(row, "floors", budget, |v| array(v, abyss_floor))
    }
    "RoleCombat" => {
      let detail = parse_snapshot_field(row, "detail", budget)?;
      if detail.get("lineup_link").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
        return Err(RecordIssue::UnsupportedLineup);
      }
      validate_json_field(row, "stat", budget, |v| combat_stat(v, version))?;
      check(combat_detail(&detail, version), "detail", "JSON 详情的结构或字段值不受支持")
    }
    "HardChallenge" => {
      check(safe_text(&row["name"]), "name", "文本格式不受支持")?;
      let mode = ChallengeV1Rule::Object(ChallengeV1Object::Mode);
      validate_challenge_json_field(row, "single", mode, version, budget)?;
      validate_challenge_json_field(row, "mp", mode, version, budget)?;
      validate_challenge_json_field(
        row,
        "blings",
        ChallengeV1Rule::Objects(ChallengeV1Object::Bling),
        version,
        budget,
      )
    }
    _ => Err(("记录", "表不支持同步").into()),
  }
}

/// 校验快照、版本、所有记录和重复主键；失败时不访问数据库。
/// @since Beta v0.14.2
fn validate_snapshot(snapshot: &str) -> Result<Records, String> {
  validate_snapshot_with_limits(snapshot, MAX_SNAPSHOT_NODES, MAX_ROWS)
}

/// 用同一预算读取外层及所有内嵌 JSON，不重新扫描已拒绝的外层结构。
/// 远程协议版本由传输层先核对，不依赖业务快照的字段顺序。
/// @since Beta v0.14.2
fn validate_snapshot_with_limits(
  snapshot: &str,
  max_nodes: usize,
  max_rows: usize,
) -> Result<Records, String> {
  let mut budget = DecodeBudget::new(max_nodes, max_rows);
  let root = parse_bounded_json(snapshot, MAX_SNAPSHOT_BYTES, JsonShape::Snapshot, &mut budget)?;
  let version = root.get("version").and_then(Value::as_u64).ok_or_else(|| INVALID.to_string())?;
  decode_records(root, version, &mut budget)
}

/// 各版共用四表结构和白名单；业务值按已识别的快照版本验证。
/// @since Beta v0.14.2
fn decode_records(
  mut root: Value,
  version: u64,
  budget: &mut DecodeBudget,
) -> Result<Records, String> {
  let mut tables = match root.get_mut("tables").map(Value::take) {
    Some(Value::Object(tables)) if tables.len() == TABLES.len() => tables,
    _ => return Err(INVALID.into()),
  };
  let mut records = Vec::with_capacity(TABLES.len());
  for table in TABLES {
    let Some(Value::Array(rows)) = tables.remove(table.name) else {
      return Err(INVALID.into());
    };
    let mut keys = HashSet::new();
    let mut result = Vec::with_capacity(rows.len());
    for value in rows {
      let Value::Object(row) = value else {
        return Err(INVALID.into());
      };
      if table.name == "HardChallenge"
        && ["single", "mp", "blings"].iter().any(|field| {
          row
            .get(*field)
            .is_some_and(|v| v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty()))
        })
      {
        // SQLite v2 迁移仅补列；当前客户端会隔离缺少详情的记录，不将 NULL 解释为无挑战。
        return Err(LEGACY_CHALLENGE.into());
      }
      validate_record(table, &row, version, budget).map_err(|issue| issue.message(table))?;
      let id = if table.name == "GachaRecords" {
        row["id"].as_str().unwrap().to_owned()
      } else {
        row["id"].as_i64().unwrap().to_string()
      };
      let uid = if table.name == "GachaRecords" { "" } else { row["uid"].as_str().unwrap() };
      if !keys.insert((uid.to_owned(), id)) {
        return Err(INVALID.into());
      }
      result.push(row);
    }
    records.push(result);
  }
  Ok(records)
}

/// 只读取并限额核对本次传入主键对应的行；祈愿表仅按全局 id 检索。
/// @since Beta v0.14.2
async fn existing_row(
  tx: &mut Transaction<'_, Sqlite>,
  table: &Table,
  projection: &SchemaProjection,
  row: &Map<String, Value>,
) -> Result<Option<Map<String, Value>>, String> {
  let condition =
    if table.name == "GachaRecords" { "\"id\" = $1" } else { "\"uid\" = $1 AND \"id\" = $2" };
  let sql = format!(
    "SELECT {} FROM main.\"{}\" WHERE {}",
    projected_selection(table, projection, true),
    table.name,
    condition
  );
  // 只拼接编译期列和固定主键条件；远端主键值在后面绑定。
  let query = sqlx::query(sqlx::AssertSqlSafe(sql));
  let found = if table.name == "GachaRecords" {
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

/// 只绑定目标有的 v1 列，并按本机格式写入缺值；扩展列使用默认值，不覆盖旧记录。
/// @since Beta v0.14.2
async fn insert_record(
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

/// 只把可安全读取的本机阵容外链放回完整远端详情；不合并本机其他详情字段。
/// @since Beta v0.14.2
fn adopted_combat_detail(
  existing: &Map<String, Value>,
  incoming: &Map<String, Value>,
) -> Result<String, String> {
  let local = parse_nested(&existing["detail"]).ok_or(UNSUPPORTED_LINEUP)?;
  let link = local.get("lineup_link").and_then(Value::as_str).ok_or(UNSUPPORTED_LINEUP)?;
  if link.is_empty() {
    return Ok(incoming["detail"].as_str().ok_or(INVALID)?.to_owned());
  }
  let mut detail = parse_nested(&incoming["detail"]).ok_or(INVALID)?;
  detail.as_object_mut().ok_or(INVALID)?.insert("lineup_link".into(), Value::String(link.into()));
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
  let combat_detail =
    if table.name == "RoleCombat" { Some(adopted_combat_detail(existing, row)?) } else { None };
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

/// 对完整本机同步投影取摘要；保留原始 updated、JSON 与本机阵容外链的变化。
/// @since Beta v0.14.2
fn conflict_row_hash(table: &Table, existing: &Map<String, Value>) -> Result<[u8; 32], String> {
  let values: Vec<_> = table.columns.iter().map(|column| &existing[column.name]).collect();
  let encoded = serde_json::to_vec(&values).map_err(|_| DATABASE.to_string())?;
  Ok(Sha256::digest(encoded).into())
}

/// 排序行摘要使基线与快照行次序无关；表名、数量和域标记防止跨集合混用。
/// @since Beta v0.14.2
fn conflict_baseline(table: &Table, mut rows: Vec<[u8; 32]>) -> String {
  rows.sort_unstable();
  let mut digest = Sha256::new();
  digest.update(b"TeyvatGuide/conflicts/v1\0");
  digest.update(table.name.as_bytes());
  digest.update((rows.len() as u64).to_be_bytes());
  for row in rows {
    digest.update(row);
  }
  hex::encode(digest.finalize())
}

/// 同一事务内查重并生成完整基线；默认补缺，采用只更新所选类型的既有冲突。
/// @since Beta v0.14.2
async fn import_transaction(
  tx: &mut Transaction<'_, Sqlite>,
  records: &Records,
  budget: &mut ImportBudget,
  expected: Option<&SyncConflictBaselines>,
) -> Result<SyncImportStats, String> {
  let mut result = SyncImportStats::default();
  let mut projections = Vec::with_capacity(TABLES.len());
  for (index, table) in TABLES.iter().enumerate() {
    budget.check_time()?;
    let usage = if expected.is_some() { SchemaUse::Adopt } else { SchemaUse::Import };
    let projection = check_schema(tx, table, usage).await?;
    check_projection_rows(table, &projection, &records[index])?;
    projections.push(projection);
  }
  for (index, (table, projection)) in TABLES.iter().zip(&projections).enumerate() {
    let challenge = SyncChallengeTable::from_table(table);
    let expected_baseline =
      expected.and_then(|selected| challenge.and_then(|key| selected.get(&key)));
    let mut conflict_rows = Vec::new();
    let stats = match table.name {
      "GachaRecords" => &mut result.gacha_records,
      "SpiralAbyss" => &mut result.spiral_abyss,
      "RoleCombat" => &mut result.role_combat,
      "HardChallenge" => &mut result.hard_challenge,
      _ => return Err(INVALID.into()),
    };
    for row in &records[index] {
      budget.check_time()?;
      let existing = existing_row(tx, table, projection, row).await?;
      budget.check_time()?;
      match existing {
        None if expected.is_none() => {
          insert_record(tx, table, projection, row).await?;
          stats.inserted += 1;
        }
        None => {}
        Some(existing) => {
          budget.charge_comparison(&existing, row)?;
          let include =
            expected_baseline.is_none() && result.conflict_details.len() < MAX_CONFLICT_DETAILS;
          let fields = business_differences(table, projection, &existing, row, include);
          if fields.is_empty() {
            stats.identical += 1;
          } else {
            if challenge.is_some() {
              conflict_rows.push(conflict_row_hash(table, &existing)?);
            }
            if expected_baseline.is_some() {
              update_challenge_record(tx, table, projection, &existing, row).await?;
              stats.adopted += 1;
            } else if include {
              stats.conflicts += 1;
              result.conflict_details.push(conflict_detail(table, &fields, &existing, row));
            } else {
              stats.conflicts += 1;
              result.omitted_conflicts += 1;
            }
          }
        }
      }
    }
    if let Some(challenge) = challenge {
      let baseline = conflict_baseline(table, conflict_rows);
      if let Some(expected) = expected_baseline {
        // 所有更新仍未提交；任一所选完整集合变化都会由调用方回滚整包。
        if !expected.eq_ignore_ascii_case(&baseline) {
          return Err(CONFLICT_STALE.into());
        }
        result.conflict_baselines.insert(challenge, conflict_baseline(table, Vec::new()));
      } else {
        result.conflict_baselines.insert(challenge, baseline);
      }
    }
  }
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
async fn import_into_pool(pool: &SqlitePool, records: &Records) -> Result<SyncImportStats, String> {
  import_into_pool_with_limits(
    pool,
    records,
    MAX_IMPORT_COMPARISON_BYTES,
    Instant::now() + IMPORT_DURATION,
  )
  .await
}

/// 过期不开始提交；SQLite 取得提交锁后再检查一次，不用异步超时打断原子提交。
/// @since Beta v0.14.2
async fn import_into_pool_with_limits(
  pool: &SqlitePool,
  records: &Records,
  comparison_bytes: usize,
  deadline: Instant,
) -> Result<SyncImportStats, String> {
  import_into_pool_with_policy(pool, records, None, comparison_bytes, deadline).await
}

/// 两种写入策略共用预算、超时、显式回滚和真实提交结果；采用先取得写锁再检查基线。
/// @since Beta v0.14.2
async fn import_into_pool_with_policy(
  pool: &SqlitePool,
  records: &Records,
  expected: Option<&SyncConflictBaselines>,
  comparison_bytes: usize,
  deadline: Instant,
) -> Result<SyncImportStats, String> {
  let mut budget = ImportBudget { comparison_bytes, deadline };
  budget.check_time()?;
  let conn = timeout_at(deadline, pool.acquire()).await.map_err(|_| IMPORT_TIMEOUT)?;
  let conn = conn.map_err(|_| DATABASE)?;
  let mut connection = ImportConnection { conn, discard: false };
  budget.check_time()?;
  let begin = if expected.is_some() { "BEGIN IMMEDIATE" } else { "BEGIN" };
  let started =
    timeout_at(deadline, connection.conn.begin_with(begin)).await.map_err(|_| IMPORT_TIMEOUT)?;
  let mut tx = started.map_err(|_| DATABASE)?;
  let work = async {
    let stats = import_transaction(&mut tx, records, &mut budget, expected).await?;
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

#[cfg(test)]
#[path = "../../tests/record_sync/e2e.rs"]
mod e2e_tests;

#[cfg(test)]
#[path = "../../tests/record_sync/data.rs"]
mod tests;
