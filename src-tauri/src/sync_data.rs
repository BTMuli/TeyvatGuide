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
      include_str!("../../src/data/app/character.json"),
      include_str!("../../src/data/app/weapon.json"),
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
#[path = "sync_e2e_tests.rs"]
mod e2e_tests;

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use sqlx::sqlite::SqlitePoolOptions;

  /// 创建仅存在于内存中的测试库，并使用项目现行建表 SQL。
  /// @since Beta v0.14.2
  async fn pool() -> SqlitePool {
    let pool =
      SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::raw_sql(include_str!("../../src/plugins/Sqlite/sql/createTable.sql"))
      .execute(&pool)
      .await
      .unwrap();
    pool
  }

  /// 构造不含任何真实用户资料的祈愿记录。
  /// @since Beta v0.14.2
  fn gacha(id: &str, uid: &str, name: &str) -> Value {
    json!({"id":id,"uid":uid,"gachaType":"301","uigfType":"301","time":"2026-01-02 03:04:05",
      "itemId":"10001","name":name,"type":"角色","rank":"5","count":"1","updated":"2026-01-02 03:04:05"})
  }

  /// 构造带楼层和角色的本地资源深渊记录。
  /// @since Beta v0.14.2
  fn abyss(uid: &str, id: i64) -> Value {
    let rank = json!([{"id":10001,"value":12,"star":5}]).to_string();
    let floors = json!([{"id":12,"isUnlock":1,"winStar":3,"maxStar":3,"buff":["效果"],
      "levels":[{"id":1,"winStar":3,"maxStar":3,"upBattle":{"time":"2026-01-02 03:04:05",
        "characters":[{"id":10001,"level":90,"star":5}],
        "monsters":[{"name":"敌人","icon":"/icon/enemy/test.webp","level":100}]}}]}])
    .to_string();
    json!({"uid":uid,"id":id,"startTime":"2026-01-02 03:04:05","endTime":"2026-01-02 03:04:05",
      "totalBattleTimes":1,"totalWinTimes":1,"maxFloor":"12-3","totalStar":3,"isUnlock":1,
      "revealRank":rank,"defeatRank":rank,"damageRank":rank,"takeDamageRank":rank,
      "normalSkillRank":rank,"energySkillRank":rank,"floors":floors,"skippedFloor":null,"updated":"2026-01-02 03:04:05"})
  }

  /// 构造完整剧诗统计。
  /// @since Beta v0.14.2
  fn stat() -> Value {
    json!({"difficulty_id":1,"max_round_id":0,"heraldry":0,"get_medal_round_list":[],"medal_num":0,
      "coin_num":0,"avatar_bonus_num":0,"rent_cnt":0,"tarot_finished_cnt":0})
  }

  /// 构造含真实字段形状和合成静态资源的剧诗记录。
  /// @since Beta v0.14.2
  fn combat(uid: &str, id: i64) -> Value {
    let avatar = json!({"avatar_id":10001,"avatar_type":1,"name":"测试角色","element":"Cryo",
      "image":"https://act-webstatic.mihoyo.com/game_record/genshin/character_icon/UI_AvatarIcon_Test.png",
      "level":90,"rarity":5});
    let buff = json!({"name":"测试祝福","icon":"/UI/combat/combatCrown.webp","level":1,
      "level_effect":[{"icon":"","name":"效果","desc":"<color=#3399CC>50%<br />攻击</color>"}]});
    let round = json!({"avatars":[avatar],"choice_cards":[{"icon":"/UI/combat/test.webp","name":"卡片",
      "desc":"普通文字<br>换行","is_enhanced":false,"id":1}],"buffs":[buff],"is_get_medal":true,
      "round_id":1,"finish_time":"1767280000",
      "finish_date_time":{"year":2026,"month":1,"day":2,"hour":3,"minute":4,"second":5},
      "enemies":[{"name":"敌人","icon":"/icon/enemy/test.webp","level":95}],
      "splendour_buff":{"summary":{"desc":"分行\n测试","total_level":1},"buffs":[buff]},
      "is_tarot":false,"tarot_serial_no":0});
    let detail = json!({"rounds_data":[round],"detail_stat":stat(),"lineup_link":"","backup_avatars":[],
      "fight_statisic":{"max_defeat_avatar":null,"max_damage_avatar":null,"max_take_damage_avatar":null,
        "total_coin_consumed":null,"shortest_avatar_list":[],"total_use_time":0,"is_show_battle_stats":false}});
    json!({"uid":uid,"id":id,"startTime":"2026-01-02 03:04:05","endTime":"2026-01-02 03:04:05",
      "hasData":1,"hasDetailData":1,"stat":stat().to_string(),"detail":detail.to_string(),"updated":"2026-01-02 03:04:05"})
  }

  /// 构造含队伍、最佳伤害、赋光、颜色文字和 CDN 图像的危战记录。
  /// @since Beta v0.14.2
  fn challenge(uid: &str, id: i64, name: &str) -> Value {
    let image =
      "https://act-webstatic.mihoyo.com/game_record/genshin/character_icon/UI_AvatarIcon_Test.png";
    let side_icon = "https://act-webstatic.mihoyo.com/game_record/genshin/character_side_icon/UI_AvatarIcon_Side_Test.png";
    let monster_icon = "https://fastcdn.mihoyo.com/static-resource-v2/2026/01/02/abc_123.png";
    let single = json!({
      "best":{"difficulty":6,"second":12,"icon":"/icon/challenge/UI_LeyLineChallenge_Medal_6.webp"},
      "has_data":true,"challenge":[{"name":"敌人","second":12,
        "teams":[{"avatar_id":10001,"name":"角色","element":"Cryo","image":image,"level":90,"rarity":5,"rank":1}],
        "best_avatar":[{"avatar_id":10001,"side_icon":side_icon,"dps":"1000","type":1}],
        "monster":{"name":"敌人","level":100,"icon":monster_icon,
          "desc":["生命值<color=#3399CCFF>50%</color>","效果"],
          "tags":[{"type":"0","desc":"{SPRITE_PRESET#11001}元素"}],"monster_id":101}}]});
    let mp = json!({"best":null,"has_data":false,"challenge":[]});
    let blings = json!([{"avatar_id":10001,"name":"角色","element":"Cryo","image":image,
      "side_icon":side_icon,"rarity":5,"is_plus":true}]);
    json!({"uid":uid,"id":id,"startTime":"2026-01-02 03:04:05","endTime":"2026-01-02 03:04:05",
      "name":name,"single":single.to_string(),"mp":mp.to_string(),"blings":blings.to_string(),
      "updated":"2026-01-02 03:04:05"})
  }

  /// 构造四表快照信封。
  /// @since Beta v0.14.2
  fn snapshot(g: Vec<Value>, a: Vec<Value>, c: Vec<Value>, h: Vec<Value>) -> String {
    json!({"version":1,"tables":{"GachaRecords":g,"SpiralAbyss":a,"RoleCombat":c,"HardChallenge":h}}).to_string()
  }

  /// 独立统计夹具中的 JSON 值，不使用生产解码计数。
  /// @since Beta v0.14.2
  fn count_fixture_nodes(value: &Value) -> usize {
    1 + match value {
      Value::Array(entries) => entries.iter().map(count_fixture_nodes).sum::<usize>(),
      Value::Object(entries) => entries.values().map(count_fixture_nodes).sum::<usize>(),
      _ => 0,
    }
  }

  /// 已构造值与外部 JSON 使用相同的三版本规则及整包节点、行数预算。
  /// @since Beta v0.14.2
  #[test]
  fn constructed_snapshot_matches_wire_validation_and_budgets() {
    for version in [SNAPSHOT_V1, SNAPSHOT_V2, SNAPSHOT_V3] {
      let mut root: Value = serde_json::from_str(&snapshot(
        vec![gacha("100", "123456789", "O'Brien")],
        vec![abyss("123456789", 1)],
        vec![combat("123456789", 1)],
        vec![challenge("123456789", 1, "合成期次")],
      ))
      .unwrap();
      root["version"] = json!(version);
      let wire = root.to_string();
      let mut nodes = count_fixture_nodes(&root);
      for table in TABLES {
        for row in root["tables"][table.name].as_array().unwrap() {
          for column in table.columns.iter().filter(|column| column.kind == Kind::Json) {
            let nested: Value = serde_json::from_str(row[column.name].as_str().unwrap()).unwrap();
            nodes += count_fixture_nodes(&nested);
          }
        }
      }
      for (max_nodes, max_rows) in [(nodes - 1, 4), (nodes, 3), (nodes, 4)] {
        let expected = validate_snapshot_with_limits(&wire, max_nodes, max_rows);
        let mut budget = DecodeBudget::new(max_nodes, max_rows);
        let decoded = StrictDecoder { budget: &mut budget, shape: JsonShape::Snapshot }
          .deserialize(root.clone())
          .map_err(|_| budget.rejection.unwrap_or(INVALID).to_string());
        let actual = decoded.and_then(|value| decode_records(value, version, &mut budget));
        assert_eq!(actual, expected, "version={version}, nodes={max_nodes}, rows={max_rows}");
      }
    }
  }

  /// 普通行和内嵌 JSON 共用同一个预算，多条记录不能各自重置预算。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_decode_budget_counts_embedded_fields_across_tables() {
    let theatre = combat("123456789", 1);
    let trial = challenge("123456789", 2, "合成期次");
    let nested = ["stat", "detail"]
      .iter()
      .map(|field| &theatre[*field])
      .chain(["single", "mp", "blings"].iter().map(|field| &trial[*field]))
      .map(|text| serde_json::from_str::<Value>(text.as_str().unwrap()).unwrap())
      .map(|value| count_fixture_nodes(&value))
      .sum::<usize>();
    let wire = snapshot(vec![], vec![], vec![theatre], vec![trial]);
    let outer = count_fixture_nodes(&serde_json::from_str(&wire).unwrap());
    assert!(validate_snapshot_with_limits(&wire, outer + nested, 2).is_ok());
    assert_eq!(
      validate_snapshot_with_limits(&wire, outer + nested - 1, 2).err().as_deref(),
      Some(LIMIT)
    );
  }

  /// 行数预算在各表之间共享，使用小规模合法行核对边界。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_decode_budget_counts_rows_across_tables() {
    let wire = snapshot(
      vec![gacha("100", "123456789", "测试")],
      vec![abyss("123456789", 1)],
      vec![],
      vec![],
    );
    assert!(validate_snapshot_with_limits(&wire, 1024, 2).is_ok());
    assert_eq!(validate_snapshot_with_limits(&wire, 1024, 1).err().as_deref(), Some(LIMIT));
  }

  /// 不解析未知字段的值或在标量位置出现的容器。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_decode_budget_rejects_unknown_shapes_before_their_children() {
    let unknown = r#"{"version":1,"tables":{"Other":[0,1,2]}}"#;
    assert_eq!(validate_snapshot_with_limits(unknown, 3, 1).unwrap_err(), INVALID);
    let unknown_column = r#"{"version":1,"tables":{"GachaRecords":[{"extra":[0,1,2]}]}}"#;
    assert_eq!(validate_snapshot_with_limits(unknown_column, 5, 1).unwrap_err(), INVALID);
    let non_scalar = r#"{"version":1,"tables":{"GachaRecords":[{"name":[0,1,2]}]}}"#;
    assert_eq!(validate_snapshot_with_limits(non_scalar, 6, 1).unwrap_err(), INVALID);
  }

  /// 四表往返保留字节值；再次导入视为相同而非覆盖。
  /// @since Beta v0.14.2
  #[test]
  fn four_table_round_trip_is_insert_only_and_idempotent() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let input = snapshot(
        vec![gacha("100", "123456789", "测试")],
        vec![abyss("123456789", 1)],
        vec![combat("123456789", 1)],
        vec![challenge("123456789", 1, "第一期")],
      );
      let first = import_into_pool(&source, &validate_snapshot(&input).unwrap()).await.unwrap();
      assert_eq!(first.gacha_records.inserted, 1);
      assert_eq!(first.spiral_abyss.inserted, 1);
      assert_eq!(first.role_combat.inserted, 1);
      assert_eq!(first.hard_challenge.inserted, 1);
      let exported = export_from_pool(&source).await.unwrap();
      let destination = pool().await;
      let records = validate_snapshot(&exported).unwrap();
      let added = import_into_pool(&destination, &records).await.unwrap();
      assert_eq!(added.hard_challenge.inserted, 1);
      let same = import_into_pool(&destination, &records).await.unwrap();
      assert_eq!(same.gacha_records.identical, 1);
      assert_eq!(same.spiral_abyss.identical, 1);
      assert_eq!(same.role_combat.identical, 1);
      assert_eq!(same.hard_challenge.identical, 1);
      assert_eq!(
        serde_json::from_str::<Value>(&export_from_pool(&destination).await.unwrap()).unwrap(),
        serde_json::from_str::<Value>(&exported).unwrap()
      );
    });
  }

  /// 普通拉取只补缺并返回可复用的完整本机冲突基线，不默认采用任何战绩。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_baselines_are_stable_after_default_missing_inserts() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let local = snapshot(vec![], vec![abyss(uid, 1)], vec![], vec![]);
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let mut remote = abyss(uid, 1);
      remote["totalStar"] = json!(30);
      let incoming = snapshot(vec![], vec![remote.clone(), abyss(uid, 2)], vec![], vec![]);
      let rows = validate_snapshot(&incoming).unwrap();
      let first = serde_json::to_value(import_into_pool(&db, &rows).await.unwrap()).unwrap();
      assert_eq!(first["spiralAbyss"]["adopted"], json!(0));
      assert_eq!(first["spiralAbyss"]["inserted"], json!(1));
      assert_eq!(first["spiralAbyss"]["conflicts"], json!(1));
      let baselines = first["conflictBaselines"].as_object().unwrap();
      assert_eq!(baselines.len(), 3);
      for table in ["SpiralAbyss", "RoleCombat", "HardChallenge"] {
        let digest = baselines[table].as_str().unwrap();
        assert_eq!(digest.len(), 64);
        assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));
      }
      assert!(!baselines.contains_key("GachaRecords"));
      let reversed = snapshot(vec![], vec![abyss(uid, 2), remote], vec![], vec![]);
      let second = serde_json::to_value(
        import_into_pool(&db, &validate_snapshot(&reversed).unwrap()).await.unwrap(),
      )
      .unwrap();
      assert_eq!(first["conflictBaselines"], second["conflictBaselines"]);
      let star: i64 = sqlx::query_scalar("SELECT totalStar FROM SpiralAbyss WHERE id=1")
        .fetch_one(&db)
        .await
        .unwrap();
      assert_eq!(star, 3);
    });
  }

  /// 明确选择只采用该类型的既有冲突，不改祈愿、未选类型或另一 UID 的同一期次。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_updates_only_selected_existing_challenges() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let other_uid = "987654321";
      let local = snapshot(
        vec![gacha("100", uid, "冷刃")],
        vec![abyss(uid, 1), abyss(other_uid, 1)],
        vec![combat(uid, 1)],
        vec![challenge(uid, 1, "本机")],
      );
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let mut remote_abyss = abyss(uid, 1);
      remote_abyss["totalStar"] = json!(30);
      remote_abyss["updated"] = json!("2025-01-02 03:04:05");
      let mut remote_combat = combat(uid, 1);
      remote_combat["hasData"] = json!(0);
      let incoming = snapshot(
        vec![gacha("100", uid, "无锋剑")],
        vec![remote_abyss.clone()],
        vec![remote_combat],
        vec![challenge(uid, 1, "远端")],
      );
      let baselines = import_into_pool(&db, &validate_snapshot(&incoming).unwrap())
        .await
        .unwrap()
        .conflict_baselines;
      let expected = BTreeMap::from([(
        SyncChallengeTable::SpiralAbyss,
        baselines[&SyncChallengeTable::SpiralAbyss].clone(),
      )]);
      let instances = DbInstances::default();
      instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
      let adopted = adopt_sync_snapshot_internal(&instances, &incoming, &expected).await.unwrap();
      assert_eq!(adopted.spiral_abyss.adopted, 1);
      assert_eq!(adopted.spiral_abyss.conflicts, 0);
      assert_eq!(adopted.gacha_records.conflicts, 1);
      assert_eq!(adopted.role_combat.conflicts, 1);
      assert_eq!(adopted.hard_challenge.conflicts, 1);
      assert_eq!(adopted.conflict_details.len(), 3);
      assert!(adopted.conflict_details.iter().all(|detail| detail.table != "SpiralAbyss"));
      assert_eq!(
        adopted.conflict_baselines[&SyncChallengeTable::SpiralAbyss],
        conflict_baseline(&TABLES[1], vec![])
      );
      assert_eq!(
        export_from_pool(&db).await.unwrap(),
        snapshot(
          vec![gacha("100", uid, "冷刃")],
          vec![remote_abyss, abyss(other_uid, 1)],
          vec![combat(uid, 1)],
          vec![challenge(uid, 1, "本机")],
        )
      );
    });
  }

  /// 采用只替换战绩详情并保留本机阵容外链、额外列和行身份，不合并其他详情键。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_preserves_extensions_and_lineup_without_merging_details() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let local = combat(uid, 1);
      let initial = snapshot(vec![], vec![], vec![local.clone()], vec![]);
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      sqlx::query("ALTER TABLE RoleCombat ADD COLUMN local_note TEXT NOT NULL DEFAULT 'default'")
        .execute(&db)
        .await
        .unwrap();
      let link = "https://example.invalid/LOCAL_LINK_SENTINEL?quote='";
      let mut local_detail = parse_nested(&local["detail"]).unwrap();
      local_detail["lineup_link"] = json!(link);
      local_detail["local_only"] = json!("DO_NOT_MERGE_SENTINEL");
      sqlx::query("UPDATE RoleCombat SET detail=$1, local_note=$2")
        .bind(local_detail.to_string())
        .bind("LOCAL_COLUMN_SENTINEL")
        .execute(&db)
        .await
        .unwrap();
      let before_rowid: i64 =
        sqlx::query_scalar("SELECT rowid FROM RoleCombat").fetch_one(&db).await.unwrap();
      let mut remote = combat(uid, 1);
      let mut remote_detail = parse_nested(&remote["detail"]).unwrap();
      remote_detail["rounds_data"][0]["is_get_medal"] = json!(false);
      remote["detail"] = json!(remote_detail.to_string());
      remote["updated"] = json!("2025-01-02 03:04:05");
      let incoming = snapshot(vec![], vec![], vec![remote], vec![]);
      let rows = validate_snapshot(&incoming).unwrap();
      let baseline = import_into_pool(&db, &rows).await.unwrap();
      let expected = BTreeMap::from([(
        SyncChallengeTable::RoleCombat,
        baseline.conflict_baselines[&SyncChallengeTable::RoleCombat].clone(),
      )]);
      let adopted = import_into_pool_with_policy(
        &db,
        &rows,
        Some(&expected),
        MAX_IMPORT_COMPARISON_BYTES,
        Instant::now() + IMPORT_DURATION,
      )
      .await
      .unwrap();
      assert_eq!(adopted.role_combat.adopted, 1);
      let (rowid, detail, note): (i64, String, String) =
        sqlx::query_as("SELECT rowid, detail, local_note FROM RoleCombat")
          .fetch_one(&db)
          .await
          .unwrap();
      remote_detail["lineup_link"] = json!(link);
      assert_eq!(serde_json::from_str::<Value>(&detail).unwrap(), remote_detail);
      assert_eq!(rowid, before_rowid);
      assert_eq!(note, "LOCAL_COLUMN_SENTINEL");
      assert!(!serde_json::to_string(&adopted).unwrap().contains("SENTINEL"));
      let next = import_into_pool(&db, &rows).await.unwrap();
      assert_eq!(next.role_combat.identical, 1);
      assert_eq!(next.conflict_baselines, adopted.conflict_baselines);
    });
  }

  /// 使用真实数据入口，仅替换 SQL 插件提供的池状态，不绕过采用参数或快照校验。
  /// @since Beta v0.14.2
  async fn adopt_from_pool(
    db: &SqlitePool,
    snapshot: &str,
    expected: &SyncConflictBaselines,
  ) -> Result<SyncImportStats, String> {
    let instances = DbInstances::default();
    instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
    adopt_sync_snapshot_internal(&instances, snapshot, expected).await
  }

  /// 完整采用不受 20 条明细限制；已补缺后又消失的各类行也绝不在采用时重插。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_covers_full_sets_without_inserting_and_replay_never_writes() {
    tauri::async_runtime::block_on(async {
      use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
      };
      let db = pool().await;
      let uid = "123456789";
      let amount = MAX_CONFLICT_DETAILS + 3;
      let local = snapshot(
        vec![gacha("100", uid, "冷刃")],
        (1..=amount).map(|id| abyss(uid, id as i64)).collect(),
        vec![combat(uid, 1)],
        vec![challenge(uid, 1, "本机")],
      );
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let mut remote_abyss: Vec<_> = (1..=amount)
        .map(|id| {
          let mut row = abyss(uid, id as i64);
          row["totalStar"] = json!(30);
          row
        })
        .collect();
      remote_abyss.push(abyss(uid, 999));
      let mut remote_combat = combat(uid, 1);
      remote_combat["hasData"] = json!(0);
      let incoming = snapshot(
        vec![gacha("100", uid, "无锋剑"), gacha("200", uid, "新增")],
        remote_abyss,
        vec![remote_combat, combat(uid, 999)],
        vec![challenge(uid, 1, "远端"), challenge(uid, 999, "新增")],
      );
      let rows = validate_snapshot(&incoming).unwrap();
      let first = import_into_pool(&db, &rows).await.unwrap();
      assert_eq!(first.conflict_details.len(), MAX_CONFLICT_DETAILS);
      assert_eq!(first.omitted_conflicts, (amount + 3 - MAX_CONFLICT_DETAILS) as u64);
      let mut reversed = rows.clone();
      reversed[1].reverse();
      let reverse = import_into_pool(&db, &reversed).await.unwrap();
      assert_eq!(first.conflict_baselines, reverse.conflict_baselines);
      sqlx::raw_sql(
        "DELETE FROM GachaRecords WHERE id='200';
        DELETE FROM SpiralAbyss WHERE id=999; DELETE FROM RoleCombat WHERE id=999;
        DELETE FROM HardChallenge WHERE id=999;",
      )
      .execute(&db)
      .await
      .unwrap();
      let adopted = adopt_from_pool(&db, &incoming, &first.conflict_baselines).await.unwrap();
      assert_eq!(adopted.spiral_abyss.adopted, amount as u64);
      assert_eq!(adopted.role_combat.adopted, 1);
      assert_eq!(adopted.hard_challenge.adopted, 1);
      assert_eq!(adopted.gacha_records.adopted, 0);
      assert_eq!(adopted.gacha_records.conflicts, 1);
      assert_eq!(adopted.conflict_details.len(), 1);
      assert_eq!(adopted.omitted_conflicts, 0);
      for stats in [
        &adopted.gacha_records,
        &adopted.spiral_abyss,
        &adopted.role_combat,
        &adopted.hard_challenge,
      ] {
        assert_eq!(stats.inserted, 0);
      }
      for (table, expected) in [
        ("GachaRecords", 1),
        ("SpiralAbyss", amount as i64),
        ("RoleCombat", 1),
        ("HardChallenge", 1),
      ] {
        let sql = format!("SELECT count(*) FROM main.\"{table}\"");
        assert_eq!(
          sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql)).fetch_one(&db).await.unwrap(),
          expected
        );
      }
      let after = export_from_pool(&db).await.unwrap();
      let writes = Arc::new(AtomicUsize::new(0));
      let observed = Arc::clone(&writes);
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().set_update_hook(move |_| {
        observed.fetch_add(1, Ordering::Relaxed);
      });
      drop(conn);
      assert_eq!(
        adopt_from_pool(&db, &incoming, &first.conflict_baselines).await.err().as_deref(),
        Some(CONFLICT_STALE)
      );
      let repeat = adopt_from_pool(&db, &incoming, &adopted.conflict_baselines).await.unwrap();
      assert_eq!(
        repeat.spiral_abyss.adopted + repeat.role_combat.adopted + repeat.hard_challenge.adopted,
        0
      );
      assert_eq!(repeat.conflict_baselines, adopted.conflict_baselines);
      assert_eq!(writes.load(Ordering::Relaxed), 0);
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().remove_update_hook();
      drop(conn);
      assert_eq!(export_from_pool(&db).await.unwrap(), after);
    });
  }

  /// 未展示的后表冲突发生原始字段变化，或冲突集合缩小时，前表已执行的更新全部回滚。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_stale_hidden_conflict_rolls_back_earlier_updates() {
    tauri::async_runtime::block_on(async {
      use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
      };
      let db = pool().await;
      let uid = "123456789";
      let amount = MAX_CONFLICT_DETAILS + 3;
      let local = snapshot(
        vec![],
        vec![abyss(uid, 1)],
        vec![],
        (1..=amount).map(|id| challenge(uid, id as i64, "本机")).collect(),
      );
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let mut spiral = abyss(uid, 1);
      spiral["totalStar"] = json!(30);
      let incoming = snapshot(
        vec![],
        vec![spiral],
        vec![],
        (1..=amount).map(|id| challenge(uid, id as i64, "远端")).collect(),
      );
      let rows = validate_snapshot(&incoming).unwrap();
      for field in ["updated", "name"] {
        let preview = import_into_pool(&db, &rows).await.unwrap();
        assert!(preview.omitted_conflicts > 0);
        assert!(preview.conflict_details.iter().all(|detail| detail.id != amount.to_string()));
        let sql = match field {
          "updated" => "UPDATE HardChallenge SET updated='2026-02-03 04:05:06' WHERE id=$1",
          _ => "UPDATE HardChallenge SET name='远端' WHERE id=$1",
        };
        sqlx::query(sql).bind(amount as i64).execute(&db).await.unwrap();
        let before = export_from_pool(&db).await.unwrap();
        let observed = Arc::new(AtomicBool::new(false));
        let hook = Arc::clone(&observed);
        let mut conn = db.acquire().await.unwrap();
        conn.lock_handle().await.unwrap().set_update_hook(move |_| {
          hook.store(true, Ordering::Relaxed);
        });
        drop(conn);
        assert_eq!(
          adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.err().as_deref(),
          Some(CONFLICT_STALE)
        );
        assert!(observed.load(Ordering::Relaxed));
        let mut conn = db.acquire().await.unwrap();
        conn.lock_handle().await.unwrap().remove_update_hook();
        drop(conn);
        assert_eq!(export_from_pool(&db).await.unwrap(), before);
      }
    });
  }

  /// 本机剧诗详情不可读取或链接键不可安全保留时拒绝采用，并回滚前表更新。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_rejects_unreadable_local_lineup_and_rolls_back() {
    tauri::async_runtime::block_on(async {
      let uid = "123456789";
      for detail in [
        None,
        Some("not JSON"),
        Some("[]"),
        Some("{}"),
        Some(r#"{"lineup_link":null}"#),
        Some(r#"{"lineup_link":17}"#),
        Some(r#"{"lineup_link":"a","lineup_link":"b"}"#),
      ] {
        let db = pool().await;
        let initial = snapshot(vec![], vec![abyss(uid, 1)], vec![combat(uid, 1)], vec![]);
        import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
        sqlx::query("UPDATE RoleCombat SET detail=$1").bind(detail).execute(&db).await.unwrap();
        let mut spiral = abyss(uid, 1);
        spiral["totalStar"] = json!(30);
        let incoming = snapshot(vec![], vec![spiral], vec![combat(uid, 1)], vec![]);
        let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
        assert_eq!(
          adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.err().as_deref(),
          Some(UNSUPPORTED_LINEUP)
        );
        assert_eq!(
          sqlx::query_scalar::<_, Option<String>>("SELECT detail FROM RoleCombat")
            .fetch_one(&db)
            .await
            .unwrap()
            .as_deref(),
          detail
        );
        assert_eq!(
          sqlx::query_scalar::<_, i64>("SELECT totalStar FROM SpiralAbyss")
            .fetch_one(&db)
            .await
            .unwrap(),
          3
        );
      }
    });
  }

  /// 采用的固定类型和摘要形状在访问数据库前检查；坏包仍按原版本完整验证。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_validates_selection_and_full_snapshot_before_database_access() {
    tauri::async_runtime::block_on(async {
      let instances = DbInstances::default();
      let valid = snapshot(vec![], vec![abyss("123456789", 1)], vec![], vec![]);
      for digest in ["", "0", &"0".repeat(63), &"0".repeat(65), &"g".repeat(64), &"中".repeat(64)]
      {
        let expected = BTreeMap::from([(SyncChallengeTable::SpiralAbyss, digest.into())]);
        assert_eq!(
          adopt_sync_snapshot_internal(&instances, &valid, &expected).await.err().as_deref(),
          Some(INVALID)
        );
      }
      assert_eq!(
        adopt_sync_snapshot_internal(&instances, &valid, &BTreeMap::new()).await.err().as_deref(),
        Some(INVALID)
      );
      for table in ["GachaRecords", "Unknown", "spiralAbyss", "RoleCombat;DROP TABLE RoleCombat"] {
        assert!(
          serde_json::from_value::<SyncConflictBaselines>(json!({table: "0".repeat(64)})).is_err()
        );
      }
      let expected: SyncConflictBaselines = serde_json::from_value(json!({
        "SpiralAbyss":"a".repeat(64), "RoleCombat":"b".repeat(64), "HardChallenge":"c".repeat(64)
      }))
      .unwrap();
      assert_eq!(serde_json::to_value(&expected).unwrap().as_object().unwrap().len(), 3);
      let mut future: Value = serde_json::from_str(&valid).unwrap();
      future["version"] = json!(4);
      assert_eq!(
        adopt_sync_snapshot_internal(&instances, &future.to_string(), &expected)
          .await
          .err()
          .as_deref(),
        Some(VERSION_UNSUPPORTED)
      );
      let mut corrupt = combat("123456789", 1);
      corrupt["detail"] = json!("{}");
      let invalid = snapshot(vec![], vec![], vec![corrupt], vec![]);
      assert!(
        adopt_sync_snapshot_internal(&instances, &invalid, &expected)
          .await
          .err()
          .unwrap()
          .starts_with("SYNC_INVALID：RoleCombat.detail")
      );
      assert_eq!(
        adopt_sync_snapshot_internal(&instances, &valid, &expected).await.err().as_deref(),
        Some(STATE)
      );
    });
  }

  /// 后表比较预算耗尽时，已执行的前表采用也必须回滚，不能换成不受限的新通路。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_comparison_budget_rolls_back_pending_updates() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let local =
        validate_snapshot(&snapshot(vec![], vec![abyss(uid, 1)], vec![combat(uid, 1)], vec![]))
          .unwrap();
      import_into_pool(&db, &local).await.unwrap();
      let mut spiral = abyss(uid, 1);
      spiral["totalStar"] = json!(30);
      let mut theatre = combat(uid, 1);
      theatre["hasData"] = json!(0);
      let rows = validate_snapshot(&snapshot(vec![], vec![spiral], vec![theatre], vec![])).unwrap();
      let preview = import_into_pool(&db, &rows).await.unwrap();
      let allowance: usize = local[1][0]
        .values()
        .chain(rows[1][0].values())
        .map(|value| value.as_str().map_or(size_of::<i64>(), str::len))
        .sum();
      let before = export_from_pool(&db).await.unwrap();
      assert_eq!(
        import_into_pool_with_policy(
          &db,
          &rows,
          Some(&preview.conflict_baselines),
          allowance,
          Instant::now() + IMPORT_DURATION
        )
        .await
        .err()
        .as_deref(),
        Some(COMPARISON_LIMIT)
      );
      assert_eq!(export_from_pool(&db).await.unwrap(), before);
    });
  }

  /// 更新已在 SQLite 中执行但期限届满时，整包回滚且同一池仍可重新采用。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_deadline_rolls_back_pending_update() {
    tauri::async_runtime::block_on(async {
      use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
      };
      let db = pool().await;
      let uid = "123456789";
      let initial = snapshot(vec![], vec![abyss(uid, 1)], vec![], vec![]);
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      let mut spiral = abyss(uid, 1);
      spiral["totalStar"] = json!(30);
      let rows = validate_snapshot(&snapshot(vec![], vec![spiral], vec![], vec![])).unwrap();
      let preview = import_into_pool(&db, &rows).await.unwrap();
      let observed = Arc::new(AtomicBool::new(false));
      let hook = Arc::clone(&observed);
      let deadline = Instant::now() + Duration::from_secs(1);
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().set_update_hook(move |_| {
        hook.store(true, Ordering::Relaxed);
        std::thread::sleep(
          deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(25),
        );
      });
      drop(conn);
      let result = import_into_pool_with_policy(
        &db,
        &rows,
        Some(&preview.conflict_baselines),
        MAX_IMPORT_COMPARISON_BYTES,
        deadline,
      )
      .await;
      assert!(observed.load(Ordering::Relaxed));
      assert_eq!(result.err().as_deref(), Some(IMPORT_TIMEOUT));
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().remove_update_hook();
      drop(conn);
      assert_eq!(export_from_pool(&db).await.unwrap(), initial);
      let retry = import_into_pool_with_policy(
        &db,
        &rows,
        Some(&preview.conflict_baselines),
        MAX_IMPORT_COMPARISON_BYTES,
        Instant::now() + IMPORT_DURATION,
      )
      .await
      .unwrap();
      assert_eq!(retry.spiral_abyss.adopted, 1);
    });
  }

  /// 表级 REPLACE 冲突策略不得删除另一行，后表更新失败必须回滚前表采用。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_constraint_failure_aborts_without_replace_or_partial_commit() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      sqlx::raw_sql(
        "DROP TABLE HardChallenge; CREATE TABLE HardChallenge (
        uid TEXT, id INTEGER, startTime TEXT, endTime TEXT, name TEXT UNIQUE ON CONFLICT REPLACE,
        single TEXT, mp TEXT, blings TEXT, updated TEXT, PRIMARY KEY(uid, id));",
      )
      .execute(&db)
      .await
      .unwrap();
      let uid = "123456789";
      let initial = snapshot(
        vec![],
        vec![abyss(uid, 1)],
        vec![],
        vec![challenge(uid, 1, "待改"), challenge(uid, 2, "已有")],
      );
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      let mut spiral = abyss(uid, 1);
      spiral["totalStar"] = json!(30);
      let incoming = snapshot(vec![], vec![spiral], vec![], vec![challenge(uid, 1, "已有")]);
      let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
      assert_eq!(
        adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.err().as_deref(),
        Some(DATABASE)
      );
      assert_eq!(export_from_pool(&db).await.unwrap(), initial);
    });
  }

  /// 不插缺的采用无需扩展列默认值，仍保留既有的必填扩展数据。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_preserves_required_extension_without_insert_default() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let initial = snapshot(vec![], vec![], vec![], vec![challenge(uid, 1, "本机")]);
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      let incoming = snapshot(vec![], vec![], vec![], vec![challenge(uid, 1, "远端")]);
      let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
      sqlx::raw_sql(
        "ALTER TABLE HardChallenge RENAME TO PreviousHardChallenge;
        CREATE TABLE HardChallenge (uid TEXT, id INTEGER, startTime TEXT, endTime TEXT,
          name TEXT, single TEXT, mp TEXT, blings TEXT, updated TEXT,
          private_note TEXT NOT NULL, PRIMARY KEY(uid, id));
        INSERT INTO HardChallenge SELECT uid,id,startTime,endTime,name,single,mp,blings,updated,
          'REQUIRED_LOCAL_SENTINEL' FROM PreviousHardChallenge;
        DROP TABLE PreviousHardChallenge;",
      )
      .execute(&db)
      .await
      .unwrap();
      let result = adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.unwrap();
      assert_eq!(result.hard_challenge.adopted, 1);
      assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT private_note FROM HardChallenge")
          .fetch_one(&db)
          .await
          .unwrap(),
        "REQUIRED_LOCAL_SENTINEL"
      );
    });
  }

  /// 同 ID 的祈愿只报告业务差异，ID 不经过浮点转换，重拉仍保留原记录。
  /// @since Beta v0.14.2
  #[test]
  fn wish_conflict_explains_the_exact_name_difference_without_writing() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let id = "899999999999990001";
      let uid = "999000101";
      let local = snapshot(vec![gacha(id, uid, "冷刃")], vec![], vec![], vec![]);
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let mut wish = gacha(id, uid, "无锋剑");
      // 数据刷新时间不同不构成冲突，也不应写进解释。
      wish["updated"] = json!("2026-01-03 03:04:05");
      let incoming = snapshot(vec![wish], vec![], vec![], vec![]);
      let records = validate_snapshot(&incoming).unwrap();
      for _ in 0..2 {
        let result = serde_json::to_value(import_into_pool(&db, &records).await.unwrap()).unwrap();
        assert_eq!(
          result["gachaRecords"],
          json!({"inserted":0,"identical":0,"conflicts":1,"adopted":0})
        );
        assert_eq!(result["omittedConflicts"], json!(0));
        assert_eq!(
          result["conflictDetails"],
          json!([{
            "table":"GachaRecords","uid":uid,"id":id,"time":"2026-01-02 03:04:05","endTime":null,
            "changes":[{"field":"name","values":{"local":"冷刃","snapshot":"无锋剑"}}]
          }])
        );
        assert_eq!(export_from_pool(&db).await.unwrap(), local);
      }
    });
  }

  /// 同键的敏感旧值、未知本机列和 JSON 键都不会进入 IPC 明细。
  /// @since Beta v0.14.2
  #[test]
  fn conflict_details_do_not_echo_untrusted_values_or_nested_json() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let initial = snapshot(vec![gacha("100", uid, "冷刃")], vec![], vec![combat(uid, 1)], vec![]);
      let valid = validate_snapshot(&initial).unwrap();
      import_into_pool(&db, &valid).await.unwrap();
      sqlx::query("ALTER TABLE GachaRecords ADD COLUMN private_column TEXT")
        .execute(&db)
        .await
        .unwrap();
      sqlx::query("UPDATE GachaRecords SET name=$1, private_column=$2")
        .bind("https://example.invalid/secret?token=NAME_SENTINEL")
        .bind("COLUMN_SENTINEL")
        .execute(&db)
        .await
        .unwrap();
      let mut detail = parse_nested(&valid[2][0]["detail"]).unwrap();
      detail["lineup_link"] = json!("https://example.invalid/LINEUP_SENTINEL");
      detail["NESTED_KEY_SENTINEL"] = json!("NESTED_VALUE_SENTINEL");
      sqlx::query("UPDATE RoleCombat SET detail=$1")
        .bind(detail.to_string())
        .execute(&db)
        .await
        .unwrap();
      let result = serde_json::to_value(import_into_pool(&db, &valid).await.unwrap()).unwrap();
      let serialized = result.to_string();
      for forbidden in ["SENTINEL", "https://", "private_column", "rounds_data", "lineup_link"] {
        assert!(!serialized.contains(forbidden));
      }
      assert_eq!(result["gachaRecords"]["conflicts"], json!(1));
      assert_eq!(result["roleCombat"]["conflicts"], json!(1));
      assert_eq!(result["conflictDetails"][0]["changes"], json!([{"field":"name"}]));
      assert_eq!(
        result["conflictDetails"][1],
        json!({
          "table":"RoleCombat","uid":uid,"id":"1","time":"2026-01-02 03:04:05",
          "endTime":"2026-01-02 03:04:05","changes":[{"field":"detail"}]
        })
      );
    });
  }

  /// 明细全局限额独立于真实计数，超额的其他类别仍会计数。
  /// @since Beta v0.14.2
  #[test]
  fn conflict_details_are_bounded_but_counts_remain_exact() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let wishes = |name: &str| {
        (1..=MAX_CONFLICT_DETAILS + 1).map(|id| gacha(&format!("{id:03}"), uid, name)).collect()
      };
      let local = snapshot(wishes("冷刃"), vec![], vec![combat(uid, 1)], vec![]);
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let mut period = combat(uid, 1);
      period["hasData"] = json!(0);
      let incoming = snapshot(wishes("无锋剑"), vec![], vec![period], vec![]);
      let valid = validate_snapshot(&incoming).unwrap();
      let result = import_into_pool(&db, &valid).await.unwrap();
      assert_eq!(result.gacha_records.conflicts, (MAX_CONFLICT_DETAILS + 1) as u64);
      assert_eq!(result.role_combat.conflicts, 1);
      assert_eq!(result.conflict_details.len(), MAX_CONFLICT_DETAILS);
      assert_eq!(result.omitted_conflicts, 2);
      assert_eq!(export_from_pool(&db).await.unwrap(), local);
    });
  }

  /// 两条各自合法的同键战绩共用比对预算；超过总量时回滚先插入的祈愿。
  /// @since Beta v0.14.2
  #[test]
  fn import_budget_counts_matching_json_across_tables_and_rolls_back() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let uid = "123456789";
      let abyss = abyss(uid, 1);
      let combat = combat(uid, 1);
      let stored = snapshot(vec![], vec![abyss.clone()], vec![combat.clone()], vec![]);
      import_into_pool(&db, &validate_snapshot(&stored).unwrap()).await.unwrap();

      let padding = " ".repeat(8 * 1024);
      sqlx::query("UPDATE main.SpiralAbyss SET floors = floors || $1")
        .bind(&padding)
        .execute(&db)
        .await
        .unwrap();
      sqlx::query("UPDATE main.RoleCombat SET detail = detail || $1")
        .bind(&padding)
        .execute(&db)
        .await
        .unwrap();
      let baseline = export_from_pool(&db).await.unwrap();
      let limit = 2 * padding.len() - 1;
      for (abyss, combat) in [(vec![abyss.clone()], vec![]), (vec![], vec![combat.clone()])] {
        let wire = snapshot(vec![], abyss, combat, vec![]);
        let rows = validate_snapshot(&wire).unwrap();
        let stats =
          import_into_pool_with_limits(&db, &rows, limit, Instant::now() + Duration::from_secs(10))
            .await
            .unwrap();
        assert_eq!(stats.spiral_abyss.identical + stats.role_combat.identical, 1);
      }

      let incoming = snapshot(vec![gacha("100", uid, "测试")], vec![abyss], vec![combat], vec![]);
      let rows = validate_snapshot(&incoming).unwrap();
      let error =
        import_into_pool_with_limits(&db, &rows, limit, Instant::now() + Duration::from_secs(10))
          .await
          .err();
      assert_eq!(error.as_deref(), Some(COMPARISON_LIMIT));
      assert_eq!(export_from_pool(&db).await.unwrap(), baseline);
    });
  }

  /// 在 SQLite 已执行插入但尚未提交时到期；同一连接读回没有提交的记录。
  /// @since Beta v0.14.2
  #[test]
  fn import_budget_deadline_rolls_back_pending_insert() {
    tauri::async_runtime::block_on(async {
      use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
      };

      let db = pool().await;
      let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
      let rows = validate_snapshot(&input).unwrap();
      let mut conn = db.acquire().await.unwrap();
      let observed = Arc::new(AtomicBool::new(false));
      let in_worker = Arc::clone(&observed);
      let deadline = Instant::now() + Duration::from_secs(1);
      conn.lock_handle().await.unwrap().set_update_hook(move |_| {
        in_worker.store(true, Ordering::Relaxed);
        std::thread::sleep(
          deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(25),
        );
      });
      drop(conn);
      let error = import_into_pool_with_limits(&db, &rows, usize::MAX, deadline).await.err();
      assert!(observed.load(Ordering::Relaxed));
      assert_eq!(error.as_deref(), Some(IMPORT_TIMEOUT));
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().remove_update_hook();
      let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
      assert_eq!(count, 0);
      drop(conn);
      assert_eq!(import_into_pool(&db, &rows).await.unwrap().gacha_records.inserted, 1);
    });
  }

  /// 写入已完成，提交等待另一连接释放读锁；释放时已过期限，不能提交整包。
  /// @since Beta v0.14.2
  #[test]
  fn import_budget_deadline_prevents_commit_after_lock_wait() {
    tauri::async_runtime::block_on(async {
      use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};

      let scratch = tempfile::tempdir().unwrap();
      let options = SqliteConnectOptions::new()
        .filename(scratch.path().join("import.sqlite"))
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Delete);
      let db = SqlitePoolOptions::new().max_connections(2).connect_with(options).await.unwrap();
      sqlx::raw_sql(include_str!("../../src/plugins/Sqlite/sql/createTable.sql"))
        .execute(&db)
        .await
        .unwrap();

      let count_sql = "SELECT COUNT(*) FROM main.GachaRecords";
      let mut reader = db.begin().await.unwrap();
      assert_eq!(sqlx::query_scalar::<_, i64>(count_sql).fetch_one(&mut *reader).await.unwrap(), 0);
      let mut writer = db.acquire().await.unwrap();
      let (inserted, observed) = tokio::sync::oneshot::channel();
      let mut inserted = Some(inserted);
      writer.lock_handle().await.unwrap().set_update_hook(move |_| {
        if let Some(inserted) = inserted.take() {
          let _ = inserted.send(());
        }
      });
      drop(writer);

      let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
      let rows = validate_snapshot(&input).unwrap();
      let deadline = Instant::now() + Duration::from_secs(1);
      let (result, ()) =
        tokio::join!(import_into_pool_with_limits(&db, &rows, usize::MAX, deadline), async {
          tokio::time::timeout_at(deadline, observed).await.unwrap().unwrap();
          tokio::time::sleep_until(deadline + Duration::from_millis(100)).await;
          reader.rollback().await.unwrap();
        });
      assert_eq!(result.err().as_deref(), Some(IMPORT_TIMEOUT));
      assert_eq!(sqlx::query_scalar::<_, i64>(count_sql).fetch_one(&db).await.unwrap(), 0);
      // 显式 BEGIN 不允许嵌套，核对池中两条连接都没有过期的事务状态。
      let mut first = db.acquire().await.unwrap();
      let mut second = db.acquire().await.unwrap();
      for conn in [&mut first, &mut second] {
        conn.begin_with("BEGIN").await.unwrap().rollback().await.unwrap();
      }
      drop((first, second));
      assert_eq!(import_into_pool(&db, &rows).await.unwrap().gacha_records.inserted, 1);
      db.close().await;
    });
  }

  /// 构造跨日的完整危战期次，供同键比较用例共用。
  /// @since Beta v0.14.2
  fn challenge_period(start: &str, end: &str) -> Value {
    let mut row = challenge("123456789", 42, "一期");
    row["startTime"] = json!(start);
    row["endTime"] = json!(end);
    row
  }

  /// 同一绝对区间以不同时区的本地时间写入，双向比较不应冲突或改写。
  /// @since Beta v0.14.2
  #[test]
  fn challenge_period_wall_clock_shift_is_identical_without_rewriting() {
    tauri::async_runtime::block_on(async {
      let shanghai = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
      for local in [
        challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00"),
        challenge_period("2026-01-02 04:45:00", "2026-01-16 04:45:00"),
      ] {
        for (stored, incoming) in [(&local, &shanghai), (&shanghai, &local)] {
          let db = pool().await;
          seed_legacy_local(&db, &TABLES[3], stored).await;
          let original = export_from_pool(&db).await.unwrap();
          let wire = snapshot(vec![], vec![], vec![], vec![incoming.clone()]);
          let rows = validate_snapshot(&wire).unwrap();
          let result = import_into_pool(&db, &rows).await.unwrap();
          let stats = &result.hard_challenge;
          assert_eq!(
            (stats.inserted, stats.identical, stats.conflicts),
            (0, 1, 0),
            "{} vs {}",
            stored["startTime"],
            incoming["startTime"],
          );
          assert!(result.conflict_details.is_empty());
          assert_legacy_retained(&db, &TABLES[3], stored).await;
          assert_eq!(export_from_pool(&db).await.unwrap(), original);
        }
      }
    });
  }

  /// 不同长度、不可信的平移和真实战绩差异仍报冲突。
  /// @since Beta v0.14.2
  #[test]
  fn challenge_period_keeps_real_differences_and_other_tables_strict() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let local = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
      seed_legacy_local(&db, &TABLES[3], &local).await;
      let shifted = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
      let mut score_changed = shifted.clone();
      let mut single = parse_nested(&score_changed["single"]).unwrap();
      single["best"]["second"] = json!(13);
      score_changed["single"] = json!(single.to_string());
      for (incoming, expected_field) in [
        (challenge_period("2026-01-02 07:00:00", "2026-01-16 08:00:00"), "endTime"),
        (challenge_period("2026-01-01 15:00:00", "2026-01-15 16:00:00"), "startTime"),
        (challenge_period("2026-01-02 06:59:00", "2026-01-16 06:59:00"), "startTime"),
        (challenge_period("2026-01-01 04:45:00", "2026-01-15 04:45:00"), "startTime"),
        (score_changed, "single"),
      ] {
        let wire = snapshot(vec![], vec![], vec![], vec![incoming]);
        let result = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
        assert_eq!((result.hard_challenge.conflicts, result.hard_challenge.identical), (1, 0));
        assert!(
          result.conflict_details[0].changes.iter().any(|change| change.field == expected_field)
        );
      }
      assert_legacy_retained(&db, &TABLES[3], &local).await;

      let mut theater = combat("123456789", 42);
      for field in ["startTime", "endTime"] {
        theater[field] = local[field].clone();
      }
      seed_legacy_local(&db, &TABLES[2], &theater).await;
      for field in ["startTime", "endTime"] {
        theater[field] = shifted[field].clone();
      }
      let wire = snapshot(vec![], vec![], vec![theater], vec![]);
      let result = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
      assert_eq!((result.role_combat.conflicts, result.role_combat.identical), (1, 0));
    });
  }

  /// 明细已满时，不能将期次起止排在前面误当作没有其他业务差异。
  /// @since Beta v0.14.2
  #[test]
  fn challenge_period_keeps_real_counts_after_conflict_detail_limit() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let wishes = |name: &str| {
        (1..=MAX_CONFLICT_DETAILS).map(|id| gacha(&format!("{id:03}"), "123456789", name)).collect()
      };
      let local = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
      let mut next = local.clone();
      next["id"] = json!(43);
      let initial = snapshot(wishes("冷刃"), vec![], vec![], vec![local, next]);
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();

      let shifted = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
      let mut changed = shifted.clone();
      changed["id"] = json!(43);
      changed["name"] = json!("更新期次");
      let wire = snapshot(wishes("无锋剑"), vec![], vec![], vec![shifted, changed]);
      let result = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
      assert_eq!(result.conflict_details.len(), MAX_CONFLICT_DETAILS);
      assert_eq!((result.hard_challenge.identical, result.hard_challenge.conflicts), (1, 1));
      assert_eq!(result.omitted_conflicts, 1);
      assert_eq!(export_from_pool(&db).await.unwrap(), initial);
    });
  }

  /// 全局祈愿 id 不因 UID 不同而覆盖；复合键允许相同 id 的不同 UID。
  /// @since Beta v0.14.2
  #[test]
  fn keys_conflicts_and_uid_isolation() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let initial = snapshot(
        vec![gacha("100", "111111111", "原值")],
        vec![abyss("111111111", 1)],
        vec![],
        vec![],
      );
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      let incoming = snapshot(
        vec![gacha("100", "222222222", "不同值"), gacha("101", "222222222", "新增")],
        vec![abyss("222222222", 1)],
        vec![],
        vec![],
      );
      let result = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
      assert_eq!(result.gacha_records.conflicts, 1);
      assert_eq!(result.gacha_records.inserted, 1);
      assert_eq!(result.spiral_abyss.inserted, 1);
      let report = serde_json::to_value(result).unwrap();
      assert_eq!(report["conflictDetails"][0]["uid"], json!("222222222"));
      assert_eq!(
        report["conflictDetails"][0]["changes"],
        json!([
          {"field":"uid","values":{"local":"111111111","snapshot":"222222222"}},
          {"field":"name"}
        ])
      );
      let original: (String, String) =
        sqlx::query_as("SELECT uid, name FROM GachaRecords WHERE id = '100'")
          .fetch_one(&db)
          .await
          .unwrap();
      assert_eq!(original, ("111111111".to_string(), "原值".to_string()));
      let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM SpiralAbyss WHERE id = 1")
        .fetch_one(&db)
        .await
        .unwrap();
      assert_eq!(count, 2);
      let omissions = snapshot(vec![gacha("101", "222222222", "新增")], vec![], vec![], vec![]);
      import_into_pool(&db, &validate_snapshot(&omissions).unwrap()).await.unwrap();
      let gacha_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
      let abyss_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.SpiralAbyss").fetch_one(&db).await.unwrap();
      assert_eq!(gacha_count, 2);
      assert_eq!(abyss_count, 2);
    });
  }

  /// 即使后表插入受约束失败，前表插入也必须回滚。
  /// @since Beta v0.14.2
  #[test]
  fn database_failure_rolls_back_every_table() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      sqlx::raw_sql(
        "DROP TABLE main.HardChallenge;
        CREATE TABLE main.HardChallenge (
          uid TEXT, id INTEGER, startTime TEXT, endTime TEXT,
          name TEXT UNIQUE ON CONFLICT REPLACE, single TEXT, mp TEXT, blings TEXT, updated TEXT,
          PRIMARY KEY(uid, id)
        );",
      )
      .execute(&db)
      .await
      .unwrap();
      let initial = snapshot(vec![], vec![], vec![], vec![challenge("111111111", 1, "相同名称")]);
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      let incoming = snapshot(
        vec![gacha("101", "111111111", "新增")],
        vec![],
        vec![],
        vec![challenge("222222222", 2, "相同名称")],
      );
      assert_eq!(
        import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.err().unwrap(),
        DATABASE
      );
      let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
      assert_eq!(count, 0);
      let originals: Vec<(String, i64, String)> =
        sqlx::query_as("SELECT uid, id, name FROM main.HardChallenge")
          .fetch_all(&db)
          .await
          .unwrap();
      assert_eq!(originals, vec![("111111111".to_string(), 1, "相同名称".to_string())]);
    });
  }

  /// v2 追加的危战列按列名读写；祈愿缺值用旧版能导出的本机表示，不补造数据。
  /// @since Beta v0.14.2
  #[test]
  fn migrated_column_order_and_legacy_nulls_are_handled_without_fabrication() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      sqlx::raw_sql(
        "DROP TABLE main.HardChallenge;
        CREATE TABLE main.HardChallenge (
          id INTEGER, uid TEXT, name TEXT, startTime TEXT, endTime TEXT, updated TEXT,
          PRIMARY KEY(uid, id)
        );
        ALTER TABLE main.HardChallenge ADD single TEXT;
        ALTER TABLE main.HardChallenge ADD mp TEXT;
        ALTER TABLE main.HardChallenge ADD blings TEXT;",
      )
      .execute(&db)
      .await
      .unwrap();
      let mut historical = gacha("100", "123456789", "曾用物品");
      for key in ["itemId", "type", "rank"] {
        historical[key] = Value::Null;
      }
      let input =
        snapshot(vec![historical.clone()], vec![], vec![], vec![challenge("123456789", 1, "一期")]);
      let result = import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
      assert_eq!(result.gacha_records.inserted, 1);
      assert_eq!(result.hard_challenge.inserted, 1);
      let stored: (Option<String>, Option<String>, Option<String>) =
        sqlx::query_as("SELECT itemId, type, rank FROM main.GachaRecords")
          .fetch_one(&db)
          .await
          .unwrap();
      assert_eq!(stored, (Some(String::new()), Some("null".into()), Some("null".into())));
      assert_eq!(export_from_pool(&db).await.unwrap(), input);

      historical["itemId"] = json!("10001");
      historical["type"] = json!("武器");
      historical["rank"] = json!("3");
      let changed = validate_snapshot(&snapshot(vec![historical], vec![], vec![], vec![])).unwrap();
      let conflict = serde_json::to_value(import_into_pool(&db, &changed).await.unwrap()).unwrap();
      assert_eq!(conflict["gachaRecords"]["conflicts"], json!(1));
      assert_eq!(
        conflict["conflictDetails"][0]["changes"],
        json!([
          {"field":"itemId","values":{"local":null,"snapshot":"10001"}},
          {"field":"type","values":{"local":null,"snapshot":"武器"}},
          {"field":"rank","values":{"local":null,"snapshot":"3"}}
        ])
      );
      assert_eq!(export_from_pool(&db).await.unwrap(), input);

      sqlx::query("UPDATE main.HardChallenge SET single = NULL WHERE id = 1")
        .execute(&db)
        .await
        .unwrap();
      assert_eq!(export_from_pool(&db).await.err().unwrap(), LEGACY_CHALLENGE);
      // 目标库中的旧行按主键保留，不拿源端数据去补齐。
      let stats = import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
      assert_eq!((stats.gacha_records.inserted, stats.gacha_records.identical), (0, 1));
      assert_eq!(stats.gacha_records.conflicts, 0);
      assert_eq!(stats.hard_challenge.conflicts, 1);
      let single: Option<String> =
        sqlx::query_scalar("SELECT single FROM main.HardChallenge WHERE id = 1")
          .fetch_one(&db)
          .await
          .unwrap();
      assert!(single.is_none());
    });
  }

  /// 忽略更新时间、JSON 格式和数字记法，保留原始值并识别真实业务变化。
  /// @since Beta v0.14.2
  #[test]
  fn business_equality_is_semantic_but_array_order_matters() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let wish = gacha("100", "123456789", "测试");
      let abyss_row = abyss("123456789", 1);
      let combat_row = combat("123456789", 1);
      let challenge_row = challenge("123456789", 1, "一期");
      let initial = snapshot(
        vec![wish.clone()],
        vec![abyss_row.clone()],
        vec![combat_row.clone()],
        vec![challenge_row.clone()],
      );
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();

      let [mut wish, mut abyss_row, mut combat_row, mut challenge_row] =
        [wish, abyss_row, combat_row, challenge_row];
      for row in [&mut wish, &mut abyss_row, &mut combat_row, &mut challenge_row] {
        row["updated"] = json!("2026-02-02 03:04:05");
      }
      abyss_row["revealRank"] = json!(r#"[ { "value": 1.2e1, "star": 5.0, "id": 10001 } ]"#);
      combat_row["stat"] = json!(serde_json::to_string_pretty(&stat()).unwrap());
      challenge_row["mp"] = json!(r#" { "has_data":false, "challenge": [], "best":null } "#);
      let same =
        snapshot(vec![wish], vec![abyss_row], vec![combat_row], vec![challenge_row.clone()]);
      let stats = import_into_pool(&db, &validate_snapshot(&same).unwrap()).await.unwrap();
      assert_eq!(stats.gacha_records.identical, 1);
      assert_eq!(stats.spiral_abyss.identical, 1);
      assert_eq!(stats.role_combat.identical, 1);
      assert_eq!(stats.hard_challenge.identical, 1);
      assert!(stats.conflict_details.is_empty());
      assert_eq!(export_from_pool(&db).await.unwrap(), initial);

      let mut details = parse_nested(&challenge_row["single"]).unwrap();
      details["challenge"][0]["monster"]["desc"].as_array_mut().unwrap().reverse();
      challenge_row["single"] = json!(details.to_string());
      let changed = snapshot(vec![], vec![], vec![], vec![challenge_row]);
      let stats = import_into_pool(&db, &validate_snapshot(&changed).unwrap()).await.unwrap();
      assert_eq!(stats.hard_challenge.conflicts, 1);
      let result = serde_json::to_value(stats).unwrap();
      assert_eq!(result["conflictDetails"][0]["changes"], json!([{"field":"single"}]));
      assert_eq!(export_from_pool(&db).await.unwrap(), initial);
    });
  }

  /// 空库不发布；未证实的列重命名既不读取其值，也不产生部分导入。
  /// @since Beta v0.14.2
  #[test]
  fn empty_export_and_unrecognized_rename_fail_closed() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      assert_eq!(export_from_pool(&db).await.unwrap_err(), EMPTY);
      sqlx::query("ALTER TABLE main.SpiralAbyss RENAME COLUMN skippedFloor TO localRenamedField")
        .execute(&db)
        .await
        .unwrap();
      let incoming = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
      let error =
        import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
      assert!(error.starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor"));
      assert!(!error.contains("localRenamedField"));
      assert!(
        export_from_pool(&db)
          .await
          .unwrap_err()
          .starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor")
      );
      let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
      assert_eq!(count, 0);
    });
  }

  /// 源端的任意本地扩展值不得进入快照；目标端默认列及已存在的扩展值不被覆盖。
  /// @since Beta v0.14.2
  #[test]
  fn additive_columns_use_local_defaults_and_do_not_leak_or_overwrite() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let original = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
      let records = validate_snapshot(&original).unwrap();
      import_into_pool(&source, &records).await.unwrap();
      sqlx::raw_sql("ALTER TABLE main.GachaRecords ADD COLUMN sourceOnly TEXT;")
        .execute(&source)
        .await
        .unwrap();
      // 本地列超过单字段上限也不应影响快照大小或内容。
      sqlx::query("UPDATE main.GachaRecords SET sourceOnly = $1")
        .bind("x".repeat(MAX_FIELD_BYTES + 1))
        .execute(&source)
        .await
        .unwrap();
      assert_eq!(export_from_pool(&source).await.unwrap(), original);
      assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT length(sourceOnly) FROM main.GachaRecords")
          .fetch_one(&source)
          .await
          .unwrap(),
        (MAX_FIELD_BYTES + 1) as i64
      );

      sqlx::raw_sql(
        "ALTER TABLE main.GachaRecords ADD COLUMN localNote TEXT;
        ALTER TABLE main.GachaRecords ADD COLUMN localOrigin TEXT NOT NULL DEFAULT 'target-only';",
      )
      .execute(&target)
      .await
      .unwrap();
      let imported = import_into_pool(&target, &records).await.unwrap();
      assert_eq!(imported.gacha_records.inserted, 1);
      let values = || {
        sqlx::query_as::<_, (Option<String>, String)>(
          "SELECT localNote, localOrigin FROM main.GachaRecords",
        )
      };
      assert_eq!(values().fetch_one(&target).await.unwrap(), (None, "target-only".into()));
      sqlx::query("UPDATE main.GachaRecords SET localNote = $1, localOrigin = $2")
        .bind("local note")
        .bind("local origin")
        .execute(&target)
        .await
        .unwrap();
      let repeated = import_into_pool(&target, &records).await.unwrap();
      assert_eq!(repeated.gacha_records.identical, 1);
      assert_eq!(repeated.gacha_records.conflicts, 0);
      assert_eq!(
        values().fetch_one(&target).await.unwrap(),
        (Some("local note".into()), "local origin".into())
      );
      assert_eq!(export_from_pool(&target).await.unwrap(), original);
    });
  }

  /// 缺少历史可选列的深渊表可双向同步无值记录；有跳层值时旧库必须拒绝整包。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_abyss_projection_never_discards_skipped_floor() {
    tauri::async_runtime::block_on(async {
      let old = pool().await;
      sqlx::query("ALTER TABLE main.SpiralAbyss DROP COLUMN skippedFloor")
        .execute(&old)
        .await
        .unwrap();
      let mut row = abyss("123456789", 1);
      row["skippedFloor"] = json!("");
      let empty = snapshot(vec![], vec![row.clone()], vec![], vec![]);
      let records = validate_snapshot(&empty).unwrap();
      assert_eq!(import_into_pool(&old, &records).await.unwrap().spiral_abyss.inserted, 1);
      assert_eq!(import_into_pool(&old, &records).await.unwrap().spiral_abyss.identical, 1);
      row["skippedFloor"] = Value::Null;
      let normalized = snapshot(vec![], vec![row.clone()], vec![], vec![]);
      assert_eq!(export_from_pool(&old).await.unwrap(), normalized);
      let new = pool().await;
      assert_eq!(
        import_into_pool(&new, &validate_snapshot(&normalized).unwrap())
          .await
          .unwrap()
          .spiral_abyss
          .inserted,
        1
      );
      assert_eq!(export_from_pool(&new).await.unwrap(), normalized);
      let columns: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pragma_table_info('SpiralAbyss', 'main') WHERE name='skippedFloor'",
      )
      .fetch_one(&old)
      .await
      .unwrap();
      assert_eq!(columns, 0);

      row["skippedFloor"] = json!("09-10");
      let incoming = snapshot(vec![gacha("100", "123456789", "测试")], vec![row], vec![], vec![]);
      let error =
        import_into_pool(&old, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
      assert!(error.starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor"));
      assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM main.GachaRecords")
          .fetch_one(&old)
          .await
          .unwrap(),
        0
      );
      assert_eq!(export_from_pool(&old).await.unwrap(), normalized);
    });
  }

  /// 新增必填列只能由非空默认值填充；调整已知列的空值约束也不能凭空补值。
  /// @since Beta v0.14.2
  #[test]
  fn incompatible_required_columns_reject_the_entire_import() {
    tauri::async_runtime::block_on(async {
      let database = pool().await;
      sqlx::raw_sql(
        "DROP TABLE main.HardChallenge;
        CREATE TABLE main.HardChallenge (
          uid TEXT, id INTEGER, startTime TEXT, endTime TEXT, name TEXT,
          single TEXT, mp TEXT, blings TEXT, updated TEXT,
          privateRequired TEXT NOT NULL DEFAULT (NULL), PRIMARY KEY(uid, id)
        );",
      )
      .execute(&database)
      .await
      .unwrap();
      let incoming = snapshot(
        vec![gacha("100", "123456789", "测试")],
        vec![],
        vec![],
        vec![challenge("123456789", 1, "一期")],
      );
      let error =
        import_into_pool(&database, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
      assert!(error.starts_with("SYNC_SCHEMA：HardChallenge"));
      assert!(error.contains("没有可用的默认值"));
      assert!(!error.contains("privateRequired"));
      assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM main.GachaRecords")
          .fetch_one(&database)
          .await
          .unwrap(),
        0
      );

      let database = pool().await;
      sqlx::query("ALTER TABLE main.SpiralAbyss DROP COLUMN skippedFloor")
        .execute(&database)
        .await
        .unwrap();
      sqlx::query("ALTER TABLE main.SpiralAbyss ADD COLUMN skippedFloor TEXT NOT NULL DEFAULT ''")
        .execute(&database)
        .await
        .unwrap();
      let incoming = snapshot(
        vec![gacha("101", "123456789", "测试")],
        vec![abyss("123456789", 1)],
        vec![],
        vec![],
      );
      let error =
        import_into_pool(&database, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
      assert!(error.starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor"));
      assert!(error.contains("不允许空值"));
      assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM main.GachaRecords")
          .fetch_one(&database)
          .await
          .unwrap(),
        0
      );
    });
  }

  /// 快照业务版本有独立错误；畸形版本和 v1 额外字段仍不接受。
  /// @since Beta v0.14.2
  #[test]
  fn record_protocol_rejects_unknown_versions_separately() {
    for future in [r#"{"version":4,"future_records":[]}"#, r#"{"tables":{},"version":4}"#] {
      assert_eq!(validate_snapshot(future).unwrap_err(), VERSION_UNSUPPORTED);
    }
    for invalid in [
      "[4]",
      r#"{"version":0,"tables":{}}"#,
      r#"{"version":"2","tables":{}}"#,
      r#"{"version":2.0,"tables":{}}"#,
      r#"{"version":2,"version":1,"tables":{}}"#,
      r#"{"version":1,"tables":{},"future_records":[]}"#,
    ] {
      assert_eq!(validate_snapshot(invalid).unwrap_err(), INVALID);
    }
    assert!(
      validate_snapshot(&snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]))
        .is_ok()
    );
  }

  /// 同名临时表不能遮蔽主库或结构检查；有临时触发器时拒绝整包。
  /// @since Beta v0.14.2
  #[test]
  fn temporary_objects_cannot_redirect_writes() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      sqlx::query("CREATE TEMP TABLE GachaRecords(id TEXT, name TEXT)").execute(&db).await.unwrap();
      sqlx::query("CREATE TEMP TABLE pragma_table_list(schema TEXT, name TEXT, type TEXT)")
        .execute(&db)
        .await
        .unwrap();
      sqlx::query("INSERT INTO temp.GachaRecords VALUES('shadow', 'untouched')")
        .execute(&db)
        .await
        .unwrap();
      let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
      import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
      let main_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
      let temp_name: String =
        sqlx::query_scalar("SELECT name FROM temp.GachaRecords WHERE id = 'shadow'")
          .fetch_one(&db)
          .await
          .unwrap();
      assert_eq!(main_count, 1);
      assert_eq!(temp_name, "untouched");
      sqlx::query("CREATE TEMP TRIGGER unsafe_trigger AFTER INSERT ON main.GachaRecords BEGIN DELETE FROM GachaRecords; END")
        .execute(&db).await.unwrap();
      let another = snapshot(vec![gacha("101", "123456789", "新增")], vec![], vec![], vec![]);
      assert!(import_into_pool(&db, &validate_snapshot(&another).unwrap()).await.is_err());
      assert!(export_from_pool(&db).await.is_err());
      let main_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
      assert_eq!(main_count, 1);
    });
  }

  /// 无关的大记录不影响小包导入；同键超限仍拒绝整包并保留发布限额。
  /// @since Beta v0.14.2
  #[test]
  fn import_checks_field_limits_only_for_matching_rows() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let oversized = "x".repeat(MAX_FIELD_BYTES + 1);
      sqlx::query("INSERT INTO main.RoleCombat(uid,id,detail) VALUES ($1,$2,$3)")
        .bind("222222222")
        .bind(8_i64)
        .bind(&oversized)
        .execute(&db)
        .await
        .unwrap();
      let wish_only = snapshot(vec![gacha("100", "111111111", "测试")], vec![], vec![], vec![]);
      let stats = import_into_pool(&db, &validate_snapshot(&wish_only).unwrap()).await.unwrap();
      assert_eq!(stats.gacha_records.inserted, 1);
      assert_eq!(export_from_pool(&db).await.unwrap_err(), LIMIT);
      let instances = DbInstances::default();
      instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
      let publish_error = export_sync_snapshot_internal(&instances).await.unwrap_err();
      assert!(publish_error.starts_with("SYNC_LIMIT：本机记录"));
      assert!(publish_error.contains("没有上传"));
      assert!(publish_error.contains("备份"));

      let mixed = snapshot(
        vec![gacha("101", "111111111", "必须回滚")],
        vec![],
        vec![combat("222222222", 8)],
        vec![],
      );
      let error = import_into_pool(&db, &validate_snapshot(&mixed).unwrap()).await.err().unwrap();
      assert_eq!(error, LIMIT);
      let wishes: Vec<String> = sqlx::query_scalar("SELECT id FROM main.GachaRecords ORDER BY id")
        .fetch_all(&db)
        .await
        .unwrap();
      assert_eq!(wishes, ["100"]);
      let length: i64 =
        sqlx::query_scalar("SELECT length(detail) FROM main.RoleCombat WHERE uid=$1 AND id=$2")
          .bind("222222222")
          .bind(8_i64)
          .fetch_one(&db)
          .await
          .unwrap();
      assert_eq!(length, (MAX_FIELD_BYTES + 1) as i64);
    });
  }

  /// 两种旧版无跳层值不冲突；有实际跳层值时仍按真实冲突处理。
  /// @since Beta v0.14.2
  #[test]
  fn absent_skipped_floor_is_identical_without_rewriting_existing_rows() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let row = abyss("123456789", 1);
      assert!(row["skippedFloor"].is_null());
      let absent = validate_snapshot(&snapshot(vec![], vec![row.clone()], vec![], vec![])).unwrap();
      import_into_pool(&db, &absent).await.unwrap();
      let mut row = row;
      row["skippedFloor"] = json!("09-10");
      row["totalStar"] = json!(9);
      let skipped = validate_snapshot(&snapshot(vec![], vec![row], vec![], vec![])).unwrap();
      let null_local = import_into_pool(&db, &skipped).await.unwrap();
      let result = serde_json::to_value(null_local).unwrap();
      assert_eq!(
        result["conflictDetails"][0]["changes"],
        json!([
          {"field":"totalStar","values":{"local":3,"snapshot":9}},
          {"field":"skippedFloor","values":{"local":null,"snapshot":"09-10"}}
        ])
      );
      sqlx::query("UPDATE main.SpiralAbyss SET skippedFloor=$1 WHERE uid=$2 AND id=$3")
        .bind("")
        .bind("123456789")
        .bind(1_i64)
        .execute(&db)
        .await
        .unwrap();
      let same = import_into_pool(&db, &absent).await.unwrap();
      assert_eq!(same.spiral_abyss.identical, 1);
      assert_eq!(same.spiral_abyss.conflicts, 0);
      assert!(same.conflict_details.is_empty());
      let different = import_into_pool(&db, &skipped).await.unwrap();
      assert_eq!(different.spiral_abyss.conflicts, 1);
      let retained: Option<String> =
        sqlx::query_scalar("SELECT skippedFloor FROM main.SpiralAbyss")
          .fetch_one(&db)
          .await
          .unwrap();
      assert_eq!(retained.as_deref(), Some(""));
    });
  }

  /// 不可由本版本安全导入的本地记录也不得导出并覆盖远端快照。
  /// @since Beta v0.14.2
  #[test]
  fn export_rejects_unimportable_source() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      sqlx::query("INSERT INTO main.GachaRecords (id, uid, gachaType, uigfType, time, itemId, name, type, rank, count, updated) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
        .bind("100").bind("123456789").bind("301").bind("301").bind("2026-01-02 03:04:05")
        .bind("10001").bind("<PRIVATE_RECORD_SENTINEL>").bind("角色").bind("5").bind("1").bind("2026-01-02 03:04:05")
        .execute(&db).await.unwrap();
      assert_eq!(
        export_from_pool(&db).await.unwrap_err(),
        "SYNC_INVALID：GachaRecords.name（文本格式不受支持）；未更改数据库"
      );
      let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
      assert_eq!(count, 1);
    });
  }

  /// 嵌套详情的语法与结构错误有区分，未知键与记录内容不出现在错误中。
  /// @since Beta v0.14.2
  #[test]
  fn record_error_reports_safe_field_without_echoing_values() {
    let mut row = combat("123456789", 1);
    row["stat"] = json!("{invalid JSON PRIVATE_RECORD_SENTINEL");
    assert_eq!(
      validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap_err(),
      "SYNC_INVALID：RoleCombat.stat（不是有效的 JSON）；未更改数据库"
    );
    let mut row = combat("123456789", 1);
    let mut detail = parse_nested(&row["detail"]).unwrap();
    detail["PRIVATE_UNKNOWN_FIELD"] = json!("PRIVATE_RECORD_SENTINEL");
    row["detail"] = json!(detail.to_string());
    assert_eq!(
      validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap_err(),
      "SYNC_INVALID：RoleCombat.detail（JSON 详情的结构或字段值不受支持）；未更改数据库"
    );
  }

  /// 不导出其他表中的数据。
  /// @since Beta v0.14.2
  #[test]
  fn export_never_selects_unlisted_tables() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      sqlx::query("INSERT INTO main.GachaBRecords(id,name) VALUES('unrelated','PRIVATE_SENTINEL')")
        .execute(&db)
        .await
        .unwrap();
      sqlx::query(
        "INSERT INTO main.UserAccount(uid,cookie) VALUES('unrelated','CREDENTIAL_SENTINEL')",
      )
      .execute(&db)
      .await
      .unwrap();
      let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
      import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
      let exported = export_from_pool(&db).await.unwrap();
      assert!(!exported.contains("PRIVATE_SENTINEL"));
      assert!(!exported.contains("GachaBRecords"));
      assert!(!exported.contains("CREDENTIAL_SENTINEL"));
      assert!(!exported.contains("UserAccount"));
    });
  }

  /// 校验器拒绝重复键、重复主键、未知列、格式欺骗及超大包。
  /// @since Beta v0.14.2
  #[test]
  fn malicious_or_ambiguous_input_is_rejected() {
    let duplicate = r#"{"version":1,"version":1,"tables":{}}"#;
    assert!(validate_snapshot(duplicate).is_err());
    let duplicated_id = snapshot(
      vec![gacha("100", "111111111", "一"), gacha("100", "222222222", "二")],
      vec![],
      vec![],
      vec![],
    );
    assert!(validate_snapshot(&duplicated_id).is_err());
    let mut bad = gacha("100", "123456789", "一");
    bad["extra"] = json!("should not be dropped");
    assert!(validate_snapshot(&snapshot(vec![bad], vec![], vec![], vec![])).is_err());
    assert_eq!(validate_snapshot(&"x".repeat(MAX_SNAPSHOT_BYTES + 1)).unwrap_err(), LIMIT);
    let mut nested_duplicate = challenge("123456789", 1, "一期");
    nested_duplicate["mp"] = json!(r#"{"best":null,"best":null,"has_data":false,"challenge":[]}"#);
    assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![nested_duplicate])).is_err());
  }

  /// 业务数组和字段字节上限分别检查。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_collection_and_field_limits_are_enforced() {
    let mut oversized = abyss("123456789", 1);
    oversized["floors"] = json!(" ".repeat(MAX_FIELD_BYTES + 1));
    assert_eq!(
      validate_snapshot(&snapshot(vec![], vec![oversized], vec![], vec![])).unwrap_err(),
      LIMIT
    );
    let mut oversized = challenge("123456789", 1, "一期");
    let mut details = parse_nested(&oversized["single"]).unwrap();
    details["challenge"][0]["monster"]["desc"] = json!(vec!["描述"; MAX_ARRAY + 1]);
    oversized["single"] = json!(details.to_string());
    assert_eq!(
      validate_snapshot(&snapshot(vec![], vec![], vec![], vec![oversized])).unwrap_err(),
      "SYNC_INVALID：HardChallenge.single.challenge[].monster.desc（数组超过 256 项上限；实际类型：数组）；未更改数据库"
    );
  }

  /// 只有较新的格式可携带明确的 UTC 期次；首次拉取精确保留起止，复拉只计相同。
  /// @since Beta v0.14.2
  #[test]
  fn challenge_utc_schedule_roundtrips_without_reinterpreting_local_times() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let old = challenge("123456789", 42, "上一期");
      let mut known = challenge("123456789", 43, "本期");
      known["startTime"] = json!("2026-01-15T23:00:00.000Z");
      known["endTime"] = json!("2026-01-29T23:00:00.000Z");
      let payload = |rows, version| {
        let mut wire: Value =
          serde_json::from_str(&snapshot(vec![], vec![], vec![], rows)).unwrap();
        wire["version"] = json!(version);
        wire.to_string()
      };
      for version in [1, 2] {
        assert!(validate_snapshot(&payload(vec![known.clone()], version)).is_err());
      }
      seed_legacy_local(&source, &TABLES[3], &old).await;
      seed_legacy_local(&source, &TABLES[3], &known).await;
      let wire = export_from_pool(&source).await.unwrap();
      assert_eq!(wire, payload(vec![old.clone(), known.clone()], 3));
      let records = validate_snapshot(&wire).unwrap();
      let first = import_into_pool(&target, &records).await.unwrap();
      let second = import_into_pool(&target, &records).await.unwrap();
      assert_eq!((first.hard_challenge.inserted, second.hard_challenge.identical), (2, 2));
      for db in [&source, &target] {
        assert_legacy_retained(db, &TABLES[3], &old).await;
        assert_legacy_retained(db, &TABLES[3], &known).await;
      }

      let mut changed = known.clone();
      changed["startTime"] = json!("2026-01-16T00:00:00.000Z");
      changed["endTime"] = json!("2026-01-30T00:00:00.000Z");
      let records = validate_snapshot(&payload(vec![changed], 3)).unwrap();
      assert_eq!(import_into_pool(&target, &records).await.unwrap().hard_challenge.conflicts, 1);
      assert_legacy_retained(&target, &TABLES[3], &known).await;

      for end in [
        "2026-01-29 23:00:00",
        "2026-01-29T23:00:00.000+00:00",
        "2026-01-29T23:00:60.000Z",
        "2026-01-15T23:00:00.000Z",
        "2026-01-01T23:00:00.000Z",
      ] {
        known["endTime"] = json!(end);
        assert!(validate_snapshot(&payload(vec![known.clone()], 3)).is_err(), "{end}");
      }
    });
  }

  /// 四个用时入口分别触发 v2；整包保留祈愿，接收库的实际用时不变。
  /// @since Beta v0.14.2
  #[test]
  fn fractional_challenge_sync_roundtrips_each_seconds_field_without_loss() {
    tauri::async_runtime::block_on(async {
      for (mode, path) in [
        ("single", "/best/second"),
        ("single", "/challenge/0/second"),
        ("mp", "/best/second"),
        ("mp", "/challenge/0/second"),
      ] {
        let source = pool().await;
        let target = pool().await;
        let wish = gacha("100", "123456789", "测试");
        let mut row = challenge("123456789", 1, "一期");
        let mut detail = parse_nested(&row["single"]).unwrap();
        *detail.pointer_mut(path).unwrap() = json!(52.5);
        row[mode] = json!(detail.to_string());
        let v1 = snapshot(vec![wish.clone()], vec![], vec![], vec![row.clone()]);
        assert!(validate_snapshot(&v1).unwrap_err().contains("须为 0 到 1000000 的整数"));
        seed_legacy_local(&source, &TABLES[0], &wish).await;
        seed_legacy_local(&source, &TABLES[3], &row).await;

        let exported = export_from_pool(&source).await.unwrap();
        assert_eq!(serde_json::from_str::<Value>(&exported).unwrap()["version"], json!(2));
        let snapshot = validate_snapshot(&exported).unwrap();
        let first = import_into_pool(&target, &snapshot).await.unwrap();
        assert_eq!((first.hard_challenge.inserted, first.gacha_records.inserted), (1, 1));
        assert_legacy_retained(&source, &TABLES[3], &row).await;
        assert_legacy_retained(&target, &TABLES[3], &row).await;
        assert_legacy_retained(&target, &TABLES[0], &wish).await;
        let second = import_into_pool(&target, &snapshot).await.unwrap();
        assert_eq!((second.hard_challenge.identical, second.hard_challenge.conflicts), (1, 0));
        assert_eq!((second.gacha_records.identical, second.gacha_records.conflicts), (1, 0));
        assert_eq!(export_from_pool(&target).await.unwrap(), exported);
      }
    });
  }

  /// 为兼容旧字段而重新序列化危战详情时，仍保留完整的业务用时。
  /// @since Beta v0.14.2
  #[test]
  fn fractional_challenge_sync_preserves_seconds_when_projecting_json() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let mut row = challenge("123456789", 1, "一期");
      let seconds = "1.5777777777770001";
      let mode = row["single"].as_str().unwrap().replacen(
        "\"second\":12",
        &format!("\"second\":{seconds}"),
        1,
      );
      // 另一个旧字段使快照必须重新序列化，不能仅原样转发原 JSON 字符串。
      row["single"] = json!(mode.replace("\"type\":\"0\"", "\"type\":0"));
      seed_legacy_local(&source, &TABLES[3], &row).await;

      let exported = export_from_pool(&source).await.unwrap();
      let records = validate_snapshot(&exported).unwrap();
      import_into_pool(&target, &records).await.unwrap();
      let stored: String = sqlx::query_scalar("SELECT single FROM main.HardChallenge")
        .fetch_one(&target)
        .await
        .unwrap();
      let elapsed = stored.split_once("\"second\":").unwrap().1.split([',', '}']).next().unwrap();
      assert_eq!(elapsed.parse::<f64>().unwrap(), seconds.parse::<f64>().unwrap());
      assert!(stored.contains("\"type\":\"0\""));
      assert_legacy_retained(&source, &TABLES[3], &row).await;
      let repeat = import_into_pool(&source, &records).await.unwrap();
      assert_eq!((repeat.hard_challenge.identical, repeat.hard_challenge.conflicts), (1, 0));

      // 邻近但不同的成绩不能被比较器视作相同或覆盖本地成绩。
      let mut different = records;
      let stored_value = different[3][0]["single"].as_str().unwrap();
      different[3][0]["single"] = json!(stored_value.replacen(seconds, "1.577777777777", 1));
      let conflict = import_into_pool(&target, &different).await.unwrap();
      assert_eq!((conflict.hard_challenge.conflicts, conflict.hard_challenge.identical), (1, 0));
      assert_eq!(export_from_pool(&target).await.unwrap(), exported);
    });
  }

  /// v2 只扩大用时字段的数值精度，不接受字符串、负数、超范围值或小数难度。
  /// @since Beta v0.14.2
  #[test]
  fn fractional_challenge_sync_v2_keeps_value_and_structure_limits() {
    let mut row = challenge("123456789", 1, "一期");
    let mode = parse_nested(&row["single"]).unwrap();
    for (path, value, expected) in [
      ("/best/second", json!(-0.25), ".single.best.second"),
      ("/best/second", json!(1_000_000.5), ".single.best.second"),
      ("/challenge/0/second", json!("52.5"), ".single.challenge[].second"),
      ("/challenge/0/second", Value::Null, ".single.challenge[].second"),
      ("/best/difficulty", json!(5.5), ".single.best.difficulty"),
      ("/challenge/0/teams/0/level", json!(90.5), ".single.challenge[].teams[].level"),
    ] {
      let mut details = mode.clone();
      *details.pointer_mut(path).unwrap() = value;
      row["single"] = json!(details.to_string());
      let raw = snapshot(vec![], vec![], vec![], vec![row.clone()]);
      let mut v2 = serde_json::from_str::<Value>(&raw).unwrap();
      v2["version"] = json!(2);
      let error = validate_snapshot(&v2.to_string()).unwrap_err();
      assert!(error.starts_with(&format!("SYNC_INVALID：HardChallenge{expected}（")), "{error}");
    }
  }

  /// 同一坏字段在上传和外部快照中报告同一脱敏路径，不回写本机记录。
  /// @since Beta v0.14.2
  #[test]
  fn challenge_sync_diagnostics_identify_the_nested_field_in_both_directions() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let mut row = challenge("999000101", 31, "PRIVATE_NAME_SENTINEL");
      let mut mp = parse_nested(&row["single"]).unwrap();
      mp["challenge"][0]["best_avatar"][0]["type"] = json!(99);
      row["mp"] = json!(mp.to_string());
      let untrusted = snapshot(vec![], vec![], vec![], vec![row.clone()]);
      let expected = "SYNC_INVALID：HardChallenge.mp.challenge[].best_avatar[].type（须为 0 到 2 的整数；实际类型：数字）；未更改数据库";
      assert_eq!(validate_snapshot(&untrusted).unwrap_err(), expected);
      seed_legacy_local(&db, &TABLES[3], &row).await;
      assert_eq!(export_from_pool(&db).await.unwrap_err(), expected);
      assert_legacy_retained(&db, &TABLES[3], &row).await;
    });
  }

  /// 实机报告的数字标签只在本机投影为文本：出线可被 v1 读入、同键判同、本机不改写。
  /// @since Beta v0.14.2
  #[test]
  fn local_mp_numeric_monster_tag_types_export_as_equivalent_v1_text() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let table = &TABLES[3];
      let mut canonical = challenge("999000101", 31, "合成标签期次");
      let mut wire_mp = parse_nested(&canonical["single"]).unwrap();
      let mut local_mp = wire_mp.clone();
      let cases = [
        (json!(0), "0"),
        (json!(1.0), "1"),
        (json!(-0.0), "0"),
        (json!(1.25), "1.25"),
        (json!(9_007_199_254_740_993_u64), "9007199254740993"),
      ];
      let tag = |kind: Value| json!({"type":kind,"desc":"{SPRITE_PRESET#11001}元素"});
      wire_mp["challenge"][0]["monster"]["tags"] =
        Value::Array(cases.iter().map(|(_, text)| tag(json!(text))).collect());
      local_mp["challenge"][0]["monster"]["tags"] =
        Value::Array(cases.into_iter().map(|(number, _)| tag(number)).collect());
      canonical["mp"] = json!(wire_mp.to_string());
      let mut local = canonical.clone();
      local["mp"] = json!(local_mp.to_string());
      let untrusted = snapshot(vec![], vec![], vec![], vec![local.clone()]);
      assert_eq!(
        validate_snapshot(&untrusted).unwrap_err(),
        "SYNC_INVALID：HardChallenge.mp.challenge[].monster.tags[].type（须为文本；实际类型：数字）；未更改数据库"
      );
      seed_legacy_local(&source, table, &local).await;
      let expected = snapshot(vec![], vec![], vec![], vec![canonical]);
      let exported = export_from_pool(&source).await.unwrap();
      assert_eq!(exported, expected);
      let rows = validate_snapshot(&exported).unwrap();
      let stats = import_into_pool(&source, &rows).await.unwrap();
      assert_eq!((stats.hard_challenge.identical, stats.hard_challenge.conflicts), (1, 0));
      assert!(stats.conflict_details.is_empty());
      assert_legacy_retained(&source, table, &local).await;
      assert_eq!(import_into_pool(&target, &rows).await.unwrap().hard_challenge.inserted, 1);
      assert_eq!(export_from_pool(&target).await.unwrap(), expected);
    });
  }

  /// 只兼容该字段的数字编码，不改变标签描述或接收布尔、空值以及对象。
  /// @since Beta v0.14.2
  #[test]
  fn monster_tag_projection_does_not_coerce_unrelated_or_non_numeric_values() {
    tauri::async_runtime::block_on(async {
      let table = &TABLES[3];
      for (field, value, observed) in [
        ("type", json!(true), "布尔值"),
        ("type", Value::Null, "空值"),
        ("type", json!({"value":1}), "对象"),
        ("desc", json!(1), "数字"),
      ] {
        let db = pool().await;
        let mut row = challenge("999000101", 31, "合成标签期次");
        let mut mp = parse_nested(&row["single"]).unwrap();
        mp["challenge"][0]["monster"]["tags"][0][field] = value;
        row["mp"] = json!(mp.to_string());
        seed_legacy_local(&db, table, &row).await;
        assert_eq!(
          export_from_pool(&db).await.unwrap_err(),
          format!(
            "SYNC_INVALID：HardChallenge.mp.challenge[].monster.tags[].{field}（须为文本；实际类型：{observed}）；未更改数据库"
          )
        );
        assert_legacy_retained(&db, table, &row).await;
      }
    });
  }

  /// 缺字段、错误类型和未知附加键可区分，但报告不能回显原始文本或键。
  /// @since Beta v0.14.2
  #[test]
  fn challenge_sync_diagnostics_do_not_echo_unknown_keys_or_raw_values() {
    let mut row = challenge("999000101", 31, "PRIVATE_NAME_SENTINEL");
    let normal = parse_nested(&row["single"]).unwrap();
    let mut mp = normal.clone();
    mp["challenge"][0]["best_avatar"][0].as_object_mut().unwrap().remove("dps");
    row["mp"] = json!(mp.to_string());
    let issue =
      validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap_err();
    assert_eq!(
      issue,
      "SYNC_INVALID：HardChallenge.mp.challenge[].best_avatar[].dps（缺少必要字段；实际类型：缺失）；未更改数据库"
    );

    mp = normal.clone();
    mp["challenge"][0]["best_avatar"][0]["type"] = json!("PRIVATE_VALUE_SENTINEL");
    row["mp"] = json!(mp.to_string());
    let issue =
      validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap_err();
    assert_eq!(
      issue,
      "SYNC_INVALID：HardChallenge.mp.challenge[].best_avatar[].type（须为 0 到 2 的整数；实际类型：文本）；未更改数据库"
    );

    mp = normal.clone();
    mp["challenge"][0]["monster"]["tags"][0]["PRIVATE_KEY_SENTINEL"] =
      json!("PRIVATE_VALUE_SENTINEL");
    row["mp"] = json!(mp.to_string());
    let issue =
      validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap_err();
    assert_eq!(
      issue,
      "SYNC_INVALID：HardChallenge.mp.challenge[].monster.tags[]（含 v1 未知字段，未显示其名称；实际类型：对象）；未更改数据库"
    );

    mp = normal;
    mp["challenge"][0]["monster"]["icon"] = json!("https://example.invalid/PRIVATE_URL_SENTINEL");
    row["mp"] = json!(mp.to_string());
    let issue = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).unwrap_err();
    assert_eq!(
      issue,
      "SYNC_INVALID：HardChallenge.mp.challenge[].monster.icon（图片路径不符合 v1 白名单；实际类型：文本）；未更改数据库"
    );
  }

  /// 安全的本地与官方静态路径均可使用；拒绝任意域、动态路径和 URL 归一化欺骗。
  /// @since Beta v0.14.2
  #[test]
  fn image_boundaries_allow_only_known_static_paths() {
    for url in [
      "",
      "/icon/enemy/test.webp",
      "/icon/element/火元素.webp",
      "/WIKI/character/10001.webp",
      "https://act-webstatic.mihoyo.com/game_record/genshin/avatar_prop/avatar_prop_2000.png",
      "https://act-webstatic.hoyoverse.com:443/game_record/genshin/enemy_icon/UI_MonsterIcon_Test.webp",
      "https://webstatic.mihoyo.com/upload/static-resource/2022/02/24/abc_123.jpg",
      "https://fastcdn.hoyoverse.com/static-resource-v2/2026/01/02/abc_123.jpeg",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon/u3ce5g/UI_Test.png",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_avatar_side_icon_u3ce5g/UI_Test.png",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_monster_icon_u3ce5g/UI_Test.webp",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_role_combat_u3ce5g/UI_Test.png",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/static/player/UI_Test.png",
    ] {
      assert!(safe_image(&json!(url)), "known image rejected: {url}");
    }
    for url in [
      "https://example.com/a.png",
      "//example.com/a.png",
      "data:image/svg+xml,x",
      "/icon/../a.png",
      "/icon/%2e%2e/a.png",
      "/icon//a.png",
      "/@fs/a.png",
      "http://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png",
      "https://act-webstatic.mihoyo.com.evil.example/game_record/genshin/enemy_icon/x.png",
      "https://act-webstatic.mihoyo.com:444/game_record/genshin/enemy_icon/x.png",
      "https://user@act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png",
      "https://@act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png",
      "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png?",
      "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png#",
      "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.svg",
      "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/../x.png",
      "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/%2e%2e/x.png",
      r"https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon\x.png",
      "https://act-webstatic.mihoyo.com/api/redirect/x.png",
      "https://fastcdn.mihoyo.com/static-resource-v2/not/dated/icon.png",
      "https://upload-bbs.mihoyo.com/upload/2026/01/02/user-content.jpg",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/api/x.png",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon_evil/path/../x.png",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon/x.svg",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon/x.png?redirect=evil",
      "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon_evil.example/x.png",
    ] {
      assert!(!safe_image(&json!(url)), "dangerous image accepted: {url}");
    }
    let mut row = challenge("123456789", 1, "一期");
    let mut details = parse_nested(&row["single"]).unwrap();
    details["challenge"][0]["monster"]["icon"] = json!("https://example.com/a.png");
    row["single"] = json!(details.to_string());
    assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).is_err());
  }

  /// 写入模拟历史客户端或备份恢复产生的本机记录，不把它当作外部 v1 输入。
  /// @since Beta v0.14.2
  async fn seed_legacy_local(db: &SqlitePool, table: &Table, row: &Value) {
    let mut tx = db.begin().await.unwrap();
    let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
    insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
    tx.commit().await.unwrap();
  }

  /// 比较和导出均不得改动本机原始字面值、战绩或附加数据。
  /// @since Beta v0.14.2
  async fn assert_legacy_retained(db: &SqlitePool, table: &Table, row: &Value) {
    let mut tx = db.begin().await.unwrap();
    let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
    let raw = row.as_object().unwrap();
    assert_eq!(existing_row(&mut tx, table, &projection, raw).await.unwrap().as_ref(), Some(raw));
  }

  /// 验证单一历史写法不阻断四表快照，且源库未改写、外部 v1 仍拒绝未转换的记录。
  /// @since Beta v0.14.2
  async fn assert_legacy_roundtrip(index: usize, legacy: &Value, expected: &Value) {
    let fixtures = [
      gacha("101", "123456789", "测试"),
      abyss("123456789", 1),
      combat("123456789", 1),
      challenge("123456789", 1, "测试"),
    ];
    let payload = |row: &Value| {
      let mut fixtures = fixtures.clone();
      fixtures[index] = row.clone();
      let [g, a, c, h] = fixtures;
      snapshot(vec![g], vec![a], vec![c], vec![h])
    };
    assert!(validate_snapshot(&payload(legacy)).is_err());
    let source = pool().await;
    let target = pool().await;
    for (i, table) in TABLES.iter().enumerate() {
      seed_legacy_local(&source, table, if i == index { legacy } else { &fixtures[i] }).await;
    }
    let exported = export_from_pool(&source).await.unwrap();
    assert_eq!(exported, payload(expected));
    let records = validate_snapshot(&exported).unwrap();
    import_into_pool(&target, &records).await.unwrap();
    assert_eq!(export_from_pool(&target).await.unwrap(), exported);
    let repeated = import_into_pool(&source, &records).await.unwrap();
    for stats in
      [repeated.gacha_records, repeated.spiral_abyss, repeated.role_combat, repeated.hard_challenge]
    {
      assert_eq!((stats.inserted, stats.identical, stats.conflicts), (0, 1, 0));
    }
    assert!(repeated.conflict_details.is_empty());
    assert_eq!(repeated.omitted_conflicts, 0);
    assert_legacy_retained(&source, &TABLES[index], legacy).await;
  }

  /// 旧版 UIGF 的空道具 ID 表示未知；只投影为 v1 允许的 null。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_wish_without_item_id_roundtrips() {
    tauri::async_runtime::block_on(async {
      let mut legacy = gacha("100", "123456789", "冷刃");
      legacy["itemId"] = json!("");
      let mut expected = legacy.clone();
      expected["itemId"] = Value::Null;
      assert_legacy_roundtrip(0, &legacy, &expected).await;
    });
  }

  /// 数字默认值经过旧驱动写入为 "1.0"；仅本机投影可将其转换成整数文本。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_wish_default_count_roundtrips() {
    tauri::async_runtime::block_on(async {
      let expected = gacha("100", "123456789", "冷刃");
      let mut legacy = expected.clone();
      legacy["count"] = json!("1.0");
      assert_legacy_roundtrip(0, &legacy, &expected).await;

      let db = pool().await;
      legacy["count"] = json!("2.0");
      seed_legacy_local(&db, &TABLES[0], &legacy).await;
      assert!(
        export_from_pool(&db).await.unwrap_err().starts_with("SYNC_INVALID：GachaRecords.count")
      );
    });
  }

  /// 旧版 UIGF 的空星级表示未填，正常星级仍参与同键比较。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_wish_empty_rank_roundtrips() {
    tauri::async_runtime::block_on(async {
      let mut legacy = gacha("100", "123456789", "冷刃");
      legacy["rank"] = json!("");
      let mut expected = legacy.clone();
      expected["rank"] = Value::Null;
      assert_legacy_roundtrip(0, &legacy, &expected).await;
    });
  }

  /// 旧快照仍能读取字面缺名；只在比较缺名记录时等价，不覆盖历史名称。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_wish_undefined_name_matches_missing_but_not_real_name() {
    tauri::async_runtime::block_on(async {
      let target = pool().await;
      let old = gacha("100", "123456789", "undefined");
      let payload = |wish| snapshot(vec![wish], vec![], vec![], vec![]);
      let records = validate_snapshot(&payload(old.clone())).unwrap();
      import_into_pool(&target, &records).await.unwrap();
      assert_legacy_retained(&target, &TABLES[0], &old).await;
      let expected = gacha("100", "123456789", "");

      for missing_value in [Value::Null, json!("")] {
        let live = pool().await;
        let mut missing = expected.clone();
        missing["name"] = missing_value;
        seed_legacy_local(&live, &TABLES[0], &missing).await;
        let stats = import_into_pool(&live, &records).await.unwrap();
        assert_eq!((stats.gacha_records.identical, stats.gacha_records.conflicts), (1, 0));
        assert_legacy_retained(&live, &TABLES[0], &missing).await;
      }

      assert_eq!(export_from_pool(&target).await.unwrap(), payload(expected));
      let named = validate_snapshot(&payload(gacha("100", "123456789", "冷刃"))).unwrap();
      let stats = import_into_pool(&target, &named).await.unwrap();
      assert_eq!((stats.gacha_records.identical, stats.gacha_records.conflicts), (0, 1));
      assert_legacy_retained(&target, &TABLES[0], &old).await;
    });
  }

  /// 非空约束按插入后的值检查；只能以已有文本缺省满足祈愿列。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_wish_matches_not_null_storage_projection() {
    tauri::async_runtime::block_on(async {
      let target = pool().await;
      sqlx::raw_sql("DROP TABLE GachaRecords; CREATE TABLE GachaRecords (id TEXT PRIMARY KEY NOT NULL, uid TEXT, gachaType TEXT, uigfType TEXT, time TEXT, itemId TEXT NOT NULL, name TEXT, type TEXT NOT NULL, rank TEXT NOT NULL, count TEXT, updated TEXT);")
        .execute(&target)
        .await
        .unwrap();
      let mut row = gacha("100", "123456789", "冷刃");
      for field in ["itemId", "type", "rank"] {
        row[field] = Value::Null;
      }
      let wire = snapshot(vec![row], vec![], vec![], vec![]);
      let records = validate_snapshot(&wire).unwrap();
      let stats = import_into_pool(&target, &records).await.unwrap();
      assert_eq!(stats.gacha_records.inserted, 1);
      let stored: (String, String, String) =
        sqlx::query_as("SELECT itemId, type, rank FROM GachaRecords")
          .fetch_one(&target)
          .await
          .unwrap();
      assert_eq!(stored, ("".into(), "null".into(), "null".into()));
      assert_eq!(export_from_pool(&target).await.unwrap(), wire);
    });
  }

  /// 旧导入省略名称时不阻断整包；缺名按 v1 允许的空字符串同步，原库仍保留 NULL。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_wish_without_name_roundtrips() {
    tauri::async_runtime::block_on(async {
      let mut legacy = gacha("100", "123456789", "");
      legacy["name"] = Value::Null;
      let mut expected = legacy.clone();
      expected["name"] = json!("");
      assert_legacy_roundtrip(0, &legacy, &expected).await;
    });
  }

  /// 单一胡桃缺字段只需 v3，且在整包、原库及接收库中均保持省略。
  /// @since Beta v0.14.2
  async fn assert_v3_omission(index: usize, row: &Value, column: &str, path: &str) {
    let table = &TABLES[index];
    let source = pool().await;
    let target = pool().await;
    let wish = gacha("101", "123456789", "测试");
    seed_legacy_local(&source, &TABLES[0], &wish).await;
    seed_legacy_local(&source, table, row).await;
    let exported = export_from_pool(&source)
      .await
      .unwrap_or_else(|error| panic!("{}.{column}{path}: {error}", table.name));
    let mut root: Value = serde_json::from_str(&exported).unwrap();
    assert_eq!(root["version"], json!(3), "{}.{column}{path}", table.name);
    assert_eq!(&root["tables"][table.name][0], row);
    assert_eq!(root["tables"]["GachaRecords"][0], wish);
    let records = validate_snapshot(&exported).unwrap();
    for version in [1, 2] {
      root["version"] = json!(version);
      let error = validate_snapshot(&root.to_string()).unwrap_err();
      assert!(error.starts_with(&format!("SYNC_INVALID：{}.{column}", table.name)), "{error}");
    }
    let first = import_into_pool(&target, &records).await.unwrap();
    assert_eq!(first.gacha_records.inserted, 1);
    let first = if index == 1 { first.spiral_abyss } else { first.role_combat };
    assert_eq!((first.inserted, first.identical, first.conflicts), (1, 0, 0));
    assert_legacy_retained(&source, table, row).await;
    assert_legacy_retained(&target, table, row).await;
    let repeat = import_into_pool(&source, &records).await.unwrap();
    let repeat = if index == 1 { repeat.spiral_abyss } else { repeat.role_combat };
    assert_eq!((repeat.inserted, repeat.identical, repeat.conflicts), (0, 1, 0));
  }

  /// 分别验证深渊六种排行可保留缺省星级；不改变角色阵容的星级规则。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_preserves_each_missing_abyss_rank_star() {
    tauri::async_runtime::block_on(async {
      for column in [
        "revealRank",
        "defeatRank",
        "damageRank",
        "takeDamageRank",
        "normalSkillRank",
        "energySkillRank",
      ] {
        let mut row = abyss("123456789", 1);
        row[column] = json!(r#"[{"id":10001,"value":12}]"#);
        assert_v3_omission(1, &row, column, "/0/star").await;
      }
    });
  }

  /// 每个旧剧诗字段单独省略时，仍可保留其它字段并往返同步。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_preserves_each_missing_combat_field() {
    tauri::async_runtime::block_on(async {
      for (column, pointer, name) in [
        ("stat", "", "coin_num"),
        ("detail", "/detail_stat", "coin_num"),
        ("stat", "", "avatar_bonus_num"),
        ("detail", "/detail_stat", "avatar_bonus_num"),
        ("stat", "", "rent_cnt"),
        ("detail", "/detail_stat", "rent_cnt"),
        ("detail", "/fight_statisic/max_defeat_avatar", "avatar_icon"),
        ("detail", "/fight_statisic/max_damage_avatar", "avatar_icon"),
        ("detail", "/fight_statisic/max_take_damage_avatar", "avatar_icon"),
        ("detail", "/fight_statisic/total_coin_consumed", "avatar_icon"),
        ("detail", "/fight_statisic/shortest_avatar_list/0", "avatar_icon"),
        ("detail", "/rounds_data/0/choice_cards/0", "desc"),
        ("detail", "/rounds_data/0/choice_cards/0", "is_enhanced"),
      ] {
        let mut row = combat("123456789", 1);
        let mut info = parse_nested(&row[column]).unwrap();
        if pointer.starts_with("/fight_statisic/") {
          let summary = json!({"avatar_id":10001,"avatar_icon":"","value":12,"rarity":5});
          if pointer.ends_with("/0") {
            info["fight_statisic"]["shortest_avatar_list"] = json!([summary]);
          } else {
            *info.pointer_mut(pointer).unwrap() = summary;
          }
        }
        let omission = info.pointer_mut(pointer).unwrap().as_object_mut().unwrap().remove(name);
        assert!(omission.is_some(), "{column}{pointer}/{name}");
        row[column] = json!(info.to_string());
        assert_v3_omission(2, &row, column, &format!("{pointer}/{name}")).await;
      }
    });
  }

  /// 新发布的两处增益词条均用 v3，历史 v1、v2 仍能读取同一词条。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_publishes_combat_effect_links_but_reads_history() {
    tauri::async_runtime::block_on(async {
      let base = combat("123456789", 1);
      for path in [
        "/rounds_data/0/buffs/0/level_effect/0",
        "/rounds_data/0/splendour_buff/buffs/0/level_effect/0",
      ] {
        let source = pool().await;
        let mut row = base.clone();
        let mut detail = parse_nested(&row["detail"]).unwrap();
        detail.pointer_mut(path).unwrap()["links"] =
          json!({"123":{"id":123,"name":"术语","desc":"说明"}});
        row["detail"] = json!(detail.to_string());
        let mut root: Value =
          serde_json::from_str(&snapshot(vec![], vec![], vec![row.clone()], vec![])).unwrap();
        for version in [1, 2] {
          root["version"] = json!(version);
          assert!(validate_snapshot(&root.to_string()).is_ok(), "历史 v{version}: {path}");
        }
        seed_legacy_local(&source, &TABLES[2], &row).await;
        let exported: Value =
          serde_json::from_str(&export_from_pool(&source).await.unwrap()).unwrap();
        root["version"] = json!(3);
        assert_eq!(exported, root, "{path}");
      }
    });
  }

  /// 新版同步保留安全展示位置的短颜色和内置词条，不扩展旧版本。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_preserves_safe_challenge_descriptions() {
    tauri::async_runtime::block_on(async {
      let text = "{LINK#N210101}<color=#0af>护盾</color>{/LINK} &amp; 体力";
      let mut combat = combat("123456789", 1);
      let mut detail = parse_nested(&combat["detail"]).unwrap();
      for path in [
        "/rounds_data/0/splendour_buff/summary/desc",
        "/rounds_data/0/splendour_buff/buffs/0/level_effect/0/name",
        "/rounds_data/0/buffs/0/level_effect/0/desc",
        "/rounds_data/0/choice_cards/0/desc",
      ] {
        *detail.pointer_mut(path).unwrap() = json!(text);
      }
      let mut challenge = challenge("123456789", 1, "一期");
      let mut single = parse_nested(&challenge["single"]).unwrap();
      single["challenge"][0]["monster"]["desc"] = json!([text]);
      combat["detail"] = json!(detail.to_string());
      challenge["single"] = json!(single.to_string());
      for (index, row) in [(2, combat), (3, challenge)] {
        let db = pool().await;
        seed_legacy_local(&db, &TABLES[index], &row).await;
        let wire = export_from_pool(&db).await.unwrap();
        let target = pool().await;
        import_into_pool(&target, &validate_snapshot(&wire).unwrap()).await.unwrap();
        assert_legacy_retained(&target, &TABLES[index], &row).await;
        let mut wire: Value = serde_json::from_str(&wire).unwrap();
        assert_eq!(wire["version"], SNAPSHOT_V3);
        for version in [SNAPSHOT_V1, SNAPSHOT_V2] {
          wire["version"] = json!(version);
          assert!(validate_snapshot(&wire.to_string()).is_err());
        }
      }
    });
  }

  /// 混合版本选最高所需版本；强制重新序列化后 v3 用时仍为完全相同的小数。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_preserves_fractional_challenge_time() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let mut abyss = abyss("123456789", 1);
      abyss["damageRank"] = json!(r#"[{"id":10001,"value":12}]"#);
      let mut challenge = challenge("123456789", 1, "一期");
      let seconds = "1.5777777777770001";
      challenge["single"] = json!(
        challenge["single"]
          .as_str()
          .unwrap()
          .replacen("\"second\":12", &format!("\"second\":{seconds}"), 1)
          .replace("\"type\":\"0\"", "\"type\":0")
      );
      seed_legacy_local(&source, &TABLES[1], &abyss).await;
      seed_legacy_local(&source, &TABLES[3], &challenge).await;
      let exported = export_from_pool(&source).await.unwrap();
      assert_eq!(serde_json::from_str::<Value>(&exported).unwrap()["version"], json!(3));
      let records = validate_snapshot(&exported).unwrap();
      import_into_pool(&target, &records).await.unwrap();
      let actual: String = sqlx::query_scalar("SELECT single FROM main.HardChallenge")
        .fetch_one(&target)
        .await
        .unwrap();
      let elapsed = actual.split_once("\"second\":").unwrap().1.split([',', '}']).next().unwrap();
      assert_eq!(elapsed.parse::<f64>().unwrap(), seconds.parse::<f64>().unwrap());
      assert!(actual.contains("\"type\":\"0\""));
      assert_legacy_retained(&source, &TABLES[3], &challenge).await;
    });
  }

  /// v3 省略并不接受显式 null、坏类型、未知字段、阵容外链或缺项的战斗角色。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_still_rejects_invalid_nested_fields() {
    let mut root: Value = serde_json::from_str(&snapshot(vec![], vec![], vec![], vec![])).unwrap();
    root["version"] = json!(3);
    for (table, column, pointer, key, value) in [
      (1, "damageRank", "/0", "star", Some(Value::Null)),
      (1, "damageRank", "/0", "star", Some(json!(6))),
      (1, "damageRank", "/0", "extra", Some(json!(1))),
      (1, "floors", "/0/levels/0/upBattle/characters/0", "star", None),
      (2, "stat", "", "coin_num", Some(Value::Null)),
      (2, "stat", "", "coin_num", Some(json!("0"))),
      (2, "detail", "/detail_stat", "medal_num", None),
      (2, "detail", "/fight_statisic/max_damage_avatar", "avatar_icon", Some(Value::Null)),
      (
        2,
        "detail",
        "/fight_statisic/max_damage_avatar",
        "avatar_icon",
        Some(json!("https://example.invalid/a.png")),
      ),
      (2, "detail", "/rounds_data/0/choice_cards/0", "id", None),
      (2, "detail", "/rounds_data/0/choice_cards/0", "desc", Some(json!("<img src=x>"))),
      (2, "detail", "/rounds_data/0/choice_cards/0", "desc", Some(Value::Null)),
      (2, "detail", "/rounds_data/0/choice_cards/0", "is_enhanced", Some(json!(1))),
      (2, "detail", "/rounds_data/0/choice_cards/0", "extra", Some(json!(1))),
      (2, "detail", "", "lineup_link", Some(json!("https://example.invalid/lineup"))),
      (3, "single", "/best", "second", Some(json!(1_000_000.5))),
      (3, "single", "/best", "difficulty", Some(json!(5.5))),
    ] {
      let mut row = match table {
        1 => abyss("123456789", 1),
        2 => combat("123456789", 1),
        _ => challenge("123456789", 1, "一期"),
      };
      let mut info = parse_nested(&row[column]).unwrap();
      if pointer == "/fight_statisic/max_damage_avatar" {
        *info.pointer_mut(pointer).unwrap() = json!({"avatar_id":10001,"value":12});
      }
      let obj = info.pointer_mut(pointer).unwrap().as_object_mut().unwrap();
      if let Some(value) = value {
        obj.insert(key.into(), value);
      } else {
        obj.remove(key).unwrap();
      }
      row[column] = json!(info.to_string());
      let table = TABLES[table].name;
      root["tables"][table] = json!([row]);
      let error = validate_snapshot(&root.to_string()).unwrap_err();
      if key == "lineup_link" {
        assert_eq!(error, UNSUPPORTED_LINEUP);
      } else {
        assert!(
          error.starts_with(&format!("SYNC_INVALID：{table}.{column}")),
          "{column}{pointer}/{key}: {error}"
        );
      }
      root["tables"][table] = json!([]);
    }
  }

  /// 深渊的上半与下半都保留怪物名称和等级，仅补缺失的图标。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_abyss_without_monster_icons_roundtrips() {
    tauri::async_runtime::block_on(async {
      let mut legacy = abyss("123456789", 1);
      let mut floors = parse_nested(&legacy["floors"]).unwrap();
      let level = floors[0]["levels"][0].as_object_mut().unwrap();
      let mut battle = level["upBattle"].clone();
      battle["monsters"].as_array_mut().unwrap().push(json!({"name":"无图怪物","level":95}));
      level.insert("upBattle".into(), battle.clone());
      level.insert("downBattle".into(), battle);
      legacy["floors"] = json!(floors.to_string());
      for name in ["upBattle", "downBattle"] {
        floors[0]["levels"][0][name]["monsters"][1]["icon"] = json!("/UI/app/empty.webp");
      }
      let mut expected = legacy.clone();
      expected["floors"] = json!(floors.to_string());
      assert_legacy_roundtrip(1, &legacy, &expected).await;
    });
  }

  /// 缺日历字段的剧诗保留原绝对时间；现有日历字段仍原样保留。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_combat_round_without_calendar_date_roundtrips() {
    tauri::async_runtime::block_on(async {
      let mut legacy = combat("123456789", 1);
      let mut detail = parse_nested(&legacy["detail"]).unwrap();
      let mut round = detail["rounds_data"][0].as_object().unwrap().clone();
      round.remove("finish_date_time");
      round.insert("finish_time".into(), json!(1709251199));
      detail["rounds_data"].as_array_mut().unwrap().push(json!(round));
      legacy["detail"] = json!(detail.to_string());
      detail["rounds_data"][1]["finish_time"] = json!("1709251199");
      detail["rounds_data"][1]["finish_date_time"] =
        json!({"year":2024,"month":2,"day":29,"hour":23,"minute":59,"second":59});
      let mut expected = legacy.clone();
      expected["detail"] = json!(detail.to_string());
      assert_legacy_roundtrip(2, &legacy, &expected).await;
    });
  }

  /// 不把超出 v1 日历范围的时间或显式无效的日期伪装成合法记录。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_combat_invalid_finish_date_still_blocks_export() {
    tauri::async_runtime::block_on(async {
      for (time, date) in [("253402300800", None), ("1709251199", Some(Value::Null))] {
        let mut row = combat("123456789", 1);
        let mut detail = parse_nested(&row["detail"]).unwrap();
        let round = detail["rounds_data"][0].as_object_mut().unwrap();
        round.insert("finish_time".into(), json!(time));
        round.remove("finish_date_time");
        if let Some(date) = date {
          round.insert("finish_date_time".into(), date);
        }
        row["detail"] = json!(detail.to_string());
        let source = pool().await;
        seed_legacy_local(&source, &TABLES[2], &row).await;
        let error = export_from_pool(&source).await.unwrap_err();
        assert!(error.starts_with("SYNC_INVALID：RoleCombat.detail"));
        assert_legacy_retained(&source, &TABLES[2], &row).await;
      }
    });
  }

  /// 剧诗敌人与深渊怪物一样允许胡桃导入省略图标；不改写其他字段。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_combat_enemy_without_icon_roundtrips() {
    tauri::async_runtime::block_on(async {
      let mut legacy = combat("123456789", 1);
      let mut detail = parse_nested(&legacy["detail"]).unwrap();
      let enemy = &mut detail["rounds_data"][0]["enemies"][0];
      enemy.as_object_mut().unwrap().remove("icon");
      legacy["detail"] = json!(detail.to_string());
      detail["rounds_data"][0]["enemies"][0]["icon"] = json!("/UI/app/empty.webp");
      let mut expected = legacy.clone();
      expected["detail"] = json!(detail.to_string());
      assert_legacy_roundtrip(2, &legacy, &expected).await;
    });
  }

  /// 验证指定的角色列表缺省图标时，整包仍能拉取，已存在的图标不变。
  /// @since Beta v0.14.2
  async fn assert_combat_avatar_image_roundtrip(avatars_path: &str) {
    let mut legacy = combat("123456789", 1);
    let mut detail = parse_nested(&legacy["detail"]).unwrap();
    let avatar = detail["rounds_data"][0]["avatars"][0].clone();
    let mut missing = avatar.clone();
    missing.as_object_mut().unwrap().remove("image");
    let mut blank = avatar.clone();
    blank["avatar_id"] = json!(10002);
    blank["image"] = json!("");
    let mut present = avatar;
    present["avatar_id"] = json!(10003);
    *detail.pointer_mut(avatars_path).unwrap() = json!([missing, blank, present]);
    legacy["detail"] = json!(detail.to_string());

    detail.pointer_mut(avatars_path).unwrap()[0]["image"] = json!("/UI/app/empty.webp");
    let mut expected = legacy.clone();
    expected["detail"] = json!(detail.to_string());
    assert_legacy_roundtrip(2, &legacy, &expected).await;
  }

  /// 胡桃导入允许备用角色省略图标，已发布 v1 快照仍要求该字段。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_combat_backup_avatars_without_image_roundtrip() {
    tauri::async_runtime::block_on(assert_combat_avatar_image_roundtrip("/backup_avatars"));
  }

  /// 胡桃导入也允许回合上场角色省略图标。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_combat_round_avatars_without_image_roundtrip() {
    tauri::async_runtime::block_on(assert_combat_avatar_image_roundtrip("/rounds_data/0/avatars"));
  }

  /// 只有派生日期不同不构成冲突；同键记录的实际通关时间变化仍构成冲突。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_local_combat_derived_date_is_not_a_business_conflict() {
    tauri::async_runtime::block_on(async {
      let target = pool().await;
      let original = combat("123456789", 1);
      seed_legacy_local(&target, &TABLES[2], &original).await;
      let mut row = original.clone();
      let mut detail = parse_nested(&row["detail"]).unwrap();
      detail["rounds_data"][0]["finish_date_time"] =
        json!({"year":2026,"month":1,"day":1,"hour":15,"minute":6,"second":40});
      row["detail"] = json!(detail.to_string());
      let records =
        validate_snapshot(&snapshot(vec![], vec![], vec![row.clone()], vec![])).unwrap();
      let stats = import_into_pool(&target, &records).await.unwrap();
      assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (1, 0));

      detail["rounds_data"][0]["finish_time"] = json!("1767280001");
      row["detail"] = json!(detail.to_string());
      let records = validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap();
      let stats = import_into_pool(&target, &records).await.unwrap();
      assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (0, 1));
      assert_legacy_retained(&target, &TABLES[2], &original).await;
    });
  }

  /// 旧写入器把空字段写成字面 "null"；现代缺省和这类本机行应判为相同。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_storage_projection_accepts_historical_wish_null_text() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let table = &TABLES[0];
      let mut canonical = gacha("100", "123456789", "冷刃");
      for field in ["itemId", "type", "rank"] {
        canonical[field] = Value::Null;
      }
      let mut legacy = canonical.clone();
      for field in ["itemId", "type", "rank", "count"] {
        legacy[field] = json!("null");
      }
      assert!(validate_snapshot(&snapshot(vec![legacy.clone()], vec![], vec![], vec![])).is_err());
      seed_legacy_local(&db, table, &legacy).await;
      let expected = snapshot(vec![canonical], vec![], vec![], vec![]);
      assert_eq!(export_from_pool(&db).await.unwrap(), expected);
      let stats = import_into_pool(&db, &validate_snapshot(&expected).unwrap()).await.unwrap();
      assert_eq!((stats.gacha_records.identical, stats.gacha_records.conflicts), (1, 0));
      assert!(stats.conflict_details.is_empty());
      assert_legacy_retained(&db, table, &legacy).await;

      let invalid = pool().await;
      legacy["count"] = json!("NULL");
      seed_legacy_local(&invalid, table, &legacy).await;
      assert!(
        export_from_pool(&invalid)
          .await
          .unwrap_err()
          .starts_with("SYNC_INVALID：GachaRecords.count")
      );
    });
  }

  /// 当前页面把无上下半战斗或怪物列表的 null 与省略视为同一显示状态，不丢失跳层信息。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_storage_projection_projects_only_absent_optional_abyss_details() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let table = &TABLES[1];
      let mut canonical = abyss("123456789", 1);
      canonical["skippedFloor"] = json!("09-10");
      let mut floors = parse_nested(&canonical["floors"]).unwrap();
      let mut other_floor = floors[0].clone();
      other_floor["id"] = json!(11);
      floors.as_array_mut().unwrap().push(other_floor);
      let level = floors[0]["levels"][0].as_object_mut().unwrap();
      let mut down = level.remove("upBattle").unwrap();
      down.as_object_mut().unwrap().remove("monsters");
      level.insert("downBattle".into(), down);
      canonical["floors"] = json!(floors.to_string());
      floors[0]["levels"][0]["upBattle"] = Value::Null;
      floors[0]["levels"][0]["downBattle"]["monsters"] = Value::Null;
      let mut legacy = canonical.clone();
      legacy["floors"] = json!(floors.to_string());
      assert!(validate_snapshot(&snapshot(vec![], vec![legacy.clone()], vec![], vec![])).is_err());
      seed_legacy_local(&db, table, &legacy).await;
      let expected = snapshot(vec![], vec![canonical], vec![], vec![]);
      assert_eq!(export_from_pool(&db).await.unwrap(), expected);
      let stats = import_into_pool(&db, &validate_snapshot(&expected).unwrap()).await.unwrap();
      assert_eq!((stats.spiral_abyss.identical, stats.spiral_abyss.conflicts), (1, 0));
      assert!(stats.conflict_details.is_empty());
      assert_legacy_retained(&db, table, &legacy).await;
    });
  }

  /// 当前剧诗最短用时面板把 null 作为无队伍展示，v1 用空列表表达同一含义。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_storage_projection_handles_an_absent_combat_team() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let table = &TABLES[2];
      let canonical = combat("123456789", 1);
      let mut detail = parse_nested(&canonical["detail"]).unwrap();
      detail["fight_statisic"]["shortest_avatar_list"] = Value::Null;
      let mut legacy = canonical.clone();
      legacy["detail"] = json!(detail.to_string());
      assert!(validate_snapshot(&snapshot(vec![], vec![], vec![legacy.clone()], vec![])).is_err());
      seed_legacy_local(&db, table, &legacy).await;
      let expected = snapshot(vec![], vec![], vec![canonical], vec![]);
      assert_eq!(export_from_pool(&db).await.unwrap(), expected);
      let stats = import_into_pool(&db, &validate_snapshot(&expected).unwrap()).await.unwrap();
      assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (1, 0));
      assert!(stats.conflict_details.is_empty());
      assert_legacy_retained(&db, table, &legacy).await;
    });
  }

  /// 危战页面和备份只要求业务字段存在；允许本机有额外数据，但不把它发到 DAV。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_storage_projection_limits_challenge_objects_to_v1_fields() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let table = &TABLES[3];
      let mut canonical = challenge("123456789", 1, "兼容期次");
      let mut mp = parse_nested(&canonical["single"]).unwrap();
      canonical["mp"] = json!(mp.to_string());
      let mut blings = parse_nested(&canonical["blings"]).unwrap();
      let unlisted = json!({"cookie":"PRIVATE_SENTINEL","link":"https://example.invalid/token"});
      mp["client_revision"] = json!(1);
      mp["best"]["extra"] = unlisted.clone();
      mp["challenge"][0]["extra"] = unlisted.clone();
      mp["challenge"][0]["teams"][0]["extra"] = unlisted.clone();
      mp["challenge"][0]["best_avatar"][0]["extra"] = unlisted.clone();
      mp["challenge"][0]["monster"]["extra"] = unlisted.clone();
      mp["challenge"][0]["monster"]["tags"][0]["extra"] = unlisted.clone();
      blings[0]["extra"] = unlisted;
      let mut legacy = canonical.clone();
      legacy["mp"] = json!(mp.to_string());
      legacy["blings"] = json!(blings.to_string());
      let untrusted = snapshot(vec![], vec![], vec![], vec![legacy.clone()]);
      assert!(
        validate_snapshot(&untrusted).unwrap_err().starts_with("SYNC_INVALID：HardChallenge.mp")
      );
      seed_legacy_local(&source, table, &legacy).await;
      let expected = snapshot(vec![], vec![], vec![], vec![canonical.clone()]);
      let exported = export_from_pool(&source).await.unwrap();
      assert_eq!(exported, expected);
      assert!(!exported.contains("PRIVATE_SENTINEL"));
      let records = validate_snapshot(&exported).unwrap();
      assert_eq!(import_into_pool(&target, &records).await.unwrap().hard_challenge.inserted, 1);
      let stats = import_into_pool(&source, &records).await.unwrap();
      assert_eq!((stats.hard_challenge.identical, stats.hard_challenge.conflicts), (1, 0));
      assert!(stats.conflict_details.is_empty());
      let mut changed = parse_nested(&canonical["mp"]).unwrap();
      changed["challenge"][0]["second"] = json!(13);
      canonical["mp"] = json!(changed.to_string());
      let changed = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![canonical])).unwrap();
      let stats = serde_json::to_value(import_into_pool(&source, &changed).await.unwrap()).unwrap();
      assert_eq!(stats["hardChallenge"]["conflicts"], json!(1));
      assert_eq!(stats["conflictDetails"][0]["changes"], json!([{"field":"mp"}]));
      assert_legacy_retained(&source, table, &legacy).await;
    });
  }

  /// 单人和联机中的数字 DPS 使用 v1 文本表示，不改本机行或现有文本。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_challenge_numeric_dps_exports_as_text_without_rewriting_source() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let mut row = challenge("123456789", 1, "历史一期");
      let mut single = parse_nested(&row["single"]).unwrap();
      let mut mp = single.clone();
      single["challenge"][0]["best_avatar"][0]["dps"] = json!(1234567);
      let avatars = mp["challenge"][0]["best_avatar"].as_array_mut().unwrap();
      avatars[0]["dps"] = json!(45.125);
      let mut text = avatars[0].clone();
      text["type"] = json!(2);
      text["dps"] = json!("001.2500");
      avatars.push(text);
      row["single"] = json!(single.to_string());
      row["mp"] = json!(mp.to_string());
      assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).is_err());

      let table = &TABLES[3];
      let mut tx = source.begin().await.unwrap();
      let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
      insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
      tx.commit().await.unwrap();

      let exported = export_from_pool(&source).await.unwrap();
      let mut canonical = row.clone();
      single["challenge"][0]["best_avatar"][0]["dps"] = json!("1234567");
      mp["challenge"][0]["best_avatar"][0]["dps"] = json!("45.125");
      canonical["single"] = json!(single.to_string());
      canonical["mp"] = json!(mp.to_string());
      assert_eq!(exported, snapshot(vec![], vec![], vec![], vec![canonical.clone()]));
      let valid = validate_snapshot(&exported).unwrap();
      let remote = import_into_pool(&target, &valid).await.unwrap().hard_challenge;
      assert_eq!((remote.inserted, remote.identical, remote.conflicts), (1, 0, 0));
      let local = import_into_pool(&source, &valid).await.unwrap();
      assert_eq!(local.hard_challenge.identical, 1);
      assert!(local.conflict_details.is_empty());
      single["best"]["second"] = json!(13);
      canonical["single"] = json!(single.to_string());
      let actual = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![canonical])).unwrap();
      let result = serde_json::to_value(import_into_pool(&source, &actual).await.unwrap()).unwrap();
      assert_eq!(result["hardChallenge"]["conflicts"], json!(1));
      assert_eq!(result["conflictDetails"][0]["changes"], json!([{"field":"single"}]));
      let mut tx = source.begin().await.unwrap();
      let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
      let row = row.as_object().unwrap();
      assert_eq!(existing_row(&mut tx, table, &projection, row).await.unwrap().as_ref(), Some(row));
    });
  }

  /// 布尔、对象、空值和缺字段不是可转换的历史数值；其他字段仍使用原校验。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_challenge_dps_does_not_bypass_other_validation() {
    let table = &TABLES[3];
    for unsupported in [Some(Value::Null), Some(json!(true)), Some(json!({"value": 7})), None] {
      let mut row = challenge("123456789", 1, "历史一期");
      let mut mp = parse_nested(&row["single"]).unwrap();
      let avatar = mp["challenge"][0]["best_avatar"][0].as_object_mut().unwrap();
      match unsupported {
        Some(value) => {
          avatar.insert("dps".into(), value);
        }
        None => {
          avatar.remove("dps");
        }
      }
      row["mp"] = json!(mp.to_string());
      normalize_export_record(table, row.as_object_mut().unwrap()).unwrap();
      let error = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).unwrap_err();
      assert!(error.starts_with("SYNC_INVALID：HardChallenge.mp"));
    }

    let mut row = challenge("123456789", 1, "历史一期");
    let mut mp = parse_nested(&row["single"]).unwrap();
    mp["challenge"][0]["best_avatar"][0]["dps"] = json!(42);
    mp["challenge"][0]["best_avatar"][0]["type"] = json!(99);
    row["mp"] = json!(mp.to_string());
    normalize_export_record(table, row.as_object_mut().unwrap()).unwrap();
    assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).is_err());
  }

  /// 历史可选摘要只在 v1 快照内补为空值；接收、判同与原库保留一起验证。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_combat_fight_can_export_missing_summaries_without_rewriting_source() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let target = pool().await;
      let mut canonical = combat("123456789", 1);
      let mut full_detail = parse_nested(&canonical["detail"]).unwrap();
      full_detail["fight_statisic"]["max_damage_avatar"] =
        json!({"avatar_id": 10001, "avatar_icon": "", "value": "123456", "rarity": 5});
      full_detail["fight_statisic"]["shortest_avatar_list"] =
        json!([{"avatar_id": 10001, "avatar_icon": "", "value": 42}]);
      full_detail["fight_statisic"]["total_use_time"] = json!(124);
      full_detail["fight_statisic"]["is_show_battle_stats"] = json!(true);
      canonical["detail"] = json!(full_detail.to_string());

      let mut legacy = canonical.clone();
      full_detail["fight_statisic"].as_object_mut().unwrap().remove("max_defeat_avatar");
      legacy["detail"] = json!(full_detail.to_string());
      let mut empty_legacy = combat("123456789", 2);
      let mut empty_detail = parse_nested(&empty_legacy["detail"]).unwrap();
      empty_detail["fight_statisic"] = json!({"total_use_time":0,"is_show_battle_stats":false});
      empty_legacy["detail"] = json!(empty_detail.to_string());
      let legacy_snapshot =
        snapshot(vec![], vec![], vec![legacy.clone(), empty_legacy.clone()], vec![]);
      assert!(validate_snapshot(&legacy_snapshot).is_err());

      let table = &TABLES[2];
      let mut tx = source.begin().await.unwrap();
      let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
      for row in [&legacy, &empty_legacy] {
        insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
      }
      tx.commit().await.unwrap();

      let exported = export_from_pool(&source).await.unwrap();
      assert_eq!(
        exported,
        snapshot(vec![], vec![], vec![canonical.clone(), combat("123456789", 2)], vec![])
      );
      let validated = validate_snapshot(&exported).unwrap();
      assert_eq!(import_into_pool(&target, &validated).await.unwrap().role_combat.inserted, 2);
      let report = import_into_pool(&source, &validated).await.unwrap();
      assert_eq!(report.role_combat.identical, 2);
      assert!(report.conflict_details.is_empty());
      canonical["hasDetailData"] = json!(0);
      let actual = validate_snapshot(&snapshot(vec![], vec![], vec![canonical], vec![])).unwrap();
      let result = serde_json::to_value(import_into_pool(&source, &actual).await.unwrap()).unwrap();
      assert_eq!(result["roleCombat"]["conflicts"], json!(1));
      assert_eq!(
        result["conflictDetails"][0]["changes"],
        json!([
          {"field":"hasDetailData","values":{"local":true,"snapshot":false}}
        ])
      );
      let mut tx = source.begin().await.unwrap();
      let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
      for row in [&legacy, &empty_legacy] {
        let row = row.as_object().unwrap();
        assert_eq!(
          existing_row(&mut tx, table, &projection, row).await.unwrap().as_ref(),
          Some(row)
        );
      }
    });
  }

  /// 缺整个详情、缺必要统计、已存在的不合法值都不能被补空掩盖。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_combat_fight_does_not_mask_invalid_values_or_missing_required_fields() {
    for invalid in [
      Value::Null,
      json!({"is_show_battle_stats": true}),
      json!({"total_use_time": 124}),
      json!({"total_use_time": 124, "is_show_battle_stats": true, "max_defeat_avatar": 7}),
      json!({"total_use_time": 124, "is_show_battle_stats": true, "shortest_avatar_list": false}),
      json!({"total_use_time": 124, "is_show_battle_stats": true, "unknown_stat": 0}),
    ] {
      let mut row = combat("123456789", 1);
      let mut detail = parse_nested(&row["detail"]).unwrap();
      detail["fight_statisic"] = invalid;
      row["detail"] = json!(detail.to_string());
      normalize_export_record(&TABLES[2], row.as_object_mut().unwrap()).unwrap();
      let normalized = snapshot(vec![], vec![], vec![row], vec![]);
      assert!(
        validate_snapshot(&normalized).unwrap_err().starts_with("SYNC_INVALID：RoleCombat.detail")
      );
    }
  }

  /// 旧字段和图片只在内存中规范，同一批原始业务记录拉取后不报冲突或改库。
  /// @since Beta v0.14.2
  #[test]
  fn legacy_export_normalizes_images_and_missing_fields_without_changing_source() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let unlisted = "https://unlisted.example/art.png?key=LOCAL_IMAGE_SENTINEL";
      let placeholder = "/UI/app/empty.webp";
      let mut abyss_row = abyss("123456789", 1);
      let mut floors = parse_nested(&abyss_row["floors"]).unwrap();
      floors[0]["levels"][0]["upBattle"]["monsters"][0]["icon"] = json!(unlisted);
      abyss_row["floors"] = json!(floors.to_string());

      let mut combat_row = combat("123456789", 1);
      let mut combat_detail = parse_nested(&combat_row["detail"]).unwrap();
      let original_avatar = combat_detail["rounds_data"][0]["avatars"][0].clone();
      combat_detail["backup_avatars"] = json!([original_avatar]);
      combat_detail["rounds_data"][0]["avatars"][0]["image"] = Value::Null;
      combat_detail.as_object_mut().unwrap().remove("lineup_link");
      combat_row["detail"] = json!(combat_detail.to_string());

      let mut challenge_row = challenge("123456789", 1, "历史危战");
      let mut single = parse_nested(&challenge_row["single"]).unwrap();
      single.as_object_mut().unwrap().remove("best");
      challenge_row["single"] = json!(single.to_string());
      let mp = json!({"best":{"difficulty":6,"second":42,"icon":unlisted},
        "has_data":true,"challenge":[]});
      challenge_row["mp"] = json!(mp.to_string());

      let raw = snapshot(
        vec![],
        vec![abyss_row.clone()],
        vec![combat_row.clone()],
        vec![challenge_row.clone()],
      );
      assert!(validate_snapshot(&raw).is_err());
      let mut tx = source.begin().await.unwrap();
      for (table, row) in TABLES.iter().skip(1).zip([&abyss_row, &combat_row, &challenge_row]) {
        let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
        insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
      }
      tx.commit().await.unwrap();

      let exported = export_from_pool(&source).await.unwrap();
      assert!(!exported.contains("LOCAL_IMAGE_SENTINEL"));
      let records = validate_snapshot(&exported).unwrap();
      let mut expected_floors = floors;
      expected_floors[0]["levels"][0]["upBattle"]["monsters"][0]["icon"] = json!(placeholder);
      assert_eq!(parse_nested(&records[1][0]["floors"]).unwrap(), expected_floors);
      let mut expected_combat = combat_detail;
      expected_combat["rounds_data"][0]["avatars"][0]["image"] = json!(placeholder);
      expected_combat["lineup_link"] = json!("");
      assert_eq!(parse_nested(&records[2][0]["detail"]).unwrap(), expected_combat);
      let mut expected_single = single;
      expected_single["best"] = Value::Null;
      assert_eq!(parse_nested(&records[3][0]["single"]).unwrap(), expected_single);
      let mut expected_mp = mp;
      expected_mp["best"]["icon"] = json!(placeholder);
      assert_eq!(parse_nested(&records[3][0]["mp"]).unwrap(), expected_mp);

      let destination = pool().await;
      let inserted = import_into_pool(&destination, &records).await.unwrap();
      assert_eq!(inserted.spiral_abyss.inserted, 1);
      assert_eq!(inserted.role_combat.inserted, 1);
      assert_eq!(inserted.hard_challenge.inserted, 1);
      let again = import_into_pool(&destination, &records).await.unwrap();
      assert_eq!(again.spiral_abyss.identical, 1);
      assert_eq!(again.role_combat.identical, 1);
      assert_eq!(again.hard_challenge.identical, 1);

      let unchanged = import_into_pool(&source, &records).await.unwrap();
      let stats = [unchanged.spiral_abyss, unchanged.role_combat, unchanged.hard_challenge];
      for table in stats {
        assert_eq!(table.identical, 1);
        assert_eq!(table.inserted, 0);
        assert_eq!(table.conflicts, 0);
      }

      let mut tx = source.begin().await.unwrap();
      for (table, row) in TABLES.iter().skip(1).zip([&abyss_row, &combat_row, &challenge_row]) {
        let before = row.as_object().unwrap();
        let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
        assert_eq!(
          existing_row(&mut tx, table, &projection, before).await.unwrap().as_ref(),
          Some(before)
        );
      }
    });
  }

  /// 实库旧剧诗的缺月谕字段、数字时间与词条详情都保留业务语义。
  /// @since Beta v0.14.2
  #[test]
  fn historical_combat_rounds_and_effect_links_are_supported() {
    let mut row = combat("123456789", 1);
    let mut old_stat = stat();
    old_stat.as_object_mut().unwrap().remove("tarot_finished_cnt");
    row["stat"] = json!(old_stat.to_string());
    let mut detail = parse_nested(&row["detail"]).unwrap();
    detail["detail_stat"] = old_stat;
    let round = detail["rounds_data"][0].as_object_mut().unwrap();
    round.remove("is_tarot");
    round.remove("tarot_serial_no");
    round.insert("finish_time".into(), json!(1767280000));
    let effect = json!({"icon":"", "name":"词条测试",
      "desc":"<color=#3399CC>{LINK#N123}保留文本{/LINK}</color>",
      "links":{"123":{"id":123,"name":"说明","desc":"<color=#123456>解释</color>"}}});
    detail["rounds_data"][0]["splendour_buff"]["buffs"][0]["level_effect"] =
      json!([effect.clone()]);
    row["detail"] = json!(detail.to_string());
    normalize_export_record(&TABLES[2], row.as_object_mut().unwrap()).unwrap();
    assert!(validate_snapshot(&snapshot(vec![], vec![], vec![row.clone()], vec![])).is_ok());
    assert_eq!(parse_nested(&row["stat"]).unwrap()["tarot_finished_cnt"], json!(0));
    let normalized = parse_nested(&row["detail"]).unwrap();
    assert_eq!(normalized["detail_stat"]["tarot_finished_cnt"], json!(0));
    assert_eq!(normalized["rounds_data"][0]["is_tarot"], json!(false));
    assert_eq!(normalized["rounds_data"][0]["tarot_serial_no"], json!(0));
    assert_eq!(normalized["rounds_data"][0]["finish_time"], json!("1767280000"));
    assert_eq!(
      normalized["rounds_data"][0]["splendour_buff"]["buffs"][0]["level_effect"][0],
      effect
    );

    let mut invalid = effect;
    invalid["links"]["123"]["url"] = json!("https://example.invalid/private");
    assert!(!combat_effect(&invalid, SNAPSHOT_V1));
    assert!(!combat_effect(&invalid, SNAPSHOT_V3));
    invalid["links"]["123"].as_object_mut().unwrap().remove("url");
    invalid["links"]["123"]["desc"] = json!("<img src=x onerror=alert(1)>");
    assert!(!combat_effect(&invalid, SNAPSHOT_V1));
    assert!(!combat_effect(&invalid, SNAPSHOT_V3));
    for text in [
      "{LINK#https://example.invalid}test{/LINK}",
      "{LINK#N123}unclosed",
      "{/LINK}",
      "{LINK#N123}<img src=x>{/LINK}",
    ] {
      assert!(!marked_game_text(&json!(text), false));
      assert!(!marked_game_text(&json!(text), true));
    }
    assert!(marked_game_text(&json!("{LINK#N123}D's{/LINK}"), false));
    assert!(marked_game_text(&json!("{LINK#N123}D's{/LINK}"), true));
    // 正式 API 用 -1 标记非月谕回合，不可将其当成无效负数或改写为成绩。
    let mut round = normalized["rounds_data"][0].clone();
    round["tarot_serial_no"] = json!(-1);
    assert!(combat_round(&round, SNAPSHOT_V1));
    round["is_tarot"] = json!(true);
    assert!(!combat_round(&round, SNAPSHOT_V1));
    round["is_tarot"] = json!(false);
    round["tarot_serial_no"] = json!(-2);
    assert!(!combat_round(&round, SNAPSHOT_V1));
    let mut tarot_stat = stat();
    tarot_stat["difficulty_id"] = json!(5);
    tarot_stat.as_object_mut().unwrap().remove("tarot_finished_cnt");
    let mut version = SNAPSHOT_V1;
    assert!(!normalize_legacy_combat_stat(&mut tarot_stat, &mut version));
    assert_eq!(version, SNAPSHOT_V1);
    assert!(!combat_stat(&tarot_stat, SNAPSHOT_V3));
    let mut missing_tarot_round = combat("123456789", 2);
    let mut detail = parse_nested(&missing_tarot_round["detail"]).unwrap();
    detail["detail_stat"]["difficulty_id"] = json!(5);
    let round = detail["rounds_data"][0].as_object_mut().unwrap();
    round.remove("is_tarot");
    round.remove("tarot_serial_no");
    missing_tarot_round["detail"] = json!(detail.to_string());
    normalize_export_record(&TABLES[2], missing_tarot_round.as_object_mut().unwrap()).unwrap();
    let detail = parse_nested(&missing_tarot_round["detail"]).unwrap();
    assert!(detail["rounds_data"][0].get("is_tarot").is_none());
    assert!(!combat_detail(&detail, SNAPSHOT_V3));
  }

  /// 不猜测缺失的整个剧诗详情；保留安全的字段级错误而不泄露原内容。
  /// @since Beta v0.14.2
  #[test]
  fn unknown_combat_detail_is_not_fabricated() {
    tauri::async_runtime::block_on(async {
      let source = pool().await;
      let mut row = combat("123456789", 1);
      row["hasDetailData"] = json!(0);
      row["detail"] = json!("null");
      let mut tx = source.begin().await.unwrap();
      let table = &TABLES[2];
      let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
      insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
      tx.commit().await.unwrap();
      let error = export_from_pool(&source).await.unwrap_err();
      assert!(error.starts_with("SYNC_INVALID：RoleCombat.detail "));
      let retained: String =
        sqlx::query_scalar("SELECT detail FROM main.RoleCombat").fetch_one(&source).await.unwrap();
      assert_eq!(retained, "null");
    });
  }

  /// 导出不泄露储存中的阵容外链，合并不覆盖本机外链，也不误报冲突。
  /// @since Beta v0.14.2
  #[test]
  fn lineup_links_stay_local_and_do_not_cause_conflicts() {
    tauri::async_runtime::block_on(async {
      let db = pool().await;
      let original = combat("123456789", 1);
      let input = snapshot(vec![], vec![], vec![original.clone()], vec![]);
      import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
      let mut detail = parse_nested(&original["detail"]).unwrap();
      detail["lineup_link"] = json!("https://example.invalid/private?token=LOCAL_LINK_SENTINEL");
      let local_detail = detail.to_string();
      sqlx::query("UPDATE main.RoleCombat SET detail = $1 WHERE uid = $2 AND id = $3")
        .bind(&local_detail)
        .bind("123456789")
        .bind(1_i64)
        .execute(&db)
        .await
        .unwrap();
      let exported = export_from_pool(&db).await.unwrap();
      assert_eq!(exported, input);
      assert!(!exported.contains("LOCAL_LINK_SENTINEL"));
      let stats = import_into_pool(&db, &validate_snapshot(&exported).unwrap()).await.unwrap();
      assert_eq!(stats.role_combat.identical, 1);
      assert_eq!(stats.role_combat.conflicts, 0);
      let retained: String =
        sqlx::query_scalar("SELECT detail FROM main.RoleCombat WHERE uid = $1 AND id = $2")
          .bind("123456789")
          .bind(1_i64)
          .fetch_one(&db)
          .await
          .unwrap();
      assert_eq!(retained, local_detail);
    });
  }

  /// 含单引号的正常业务文本经同步和 SQLite 往返后原样保留。
  /// @since Beta v0.14.2
  #[test]
  fn quoted_business_text_round_trips_without_sql_restrictions() {
    tauri::async_runtime::block_on(async {
      for version in [SNAPSHOT_V1, SNAPSHOT_V2, SNAPSHOT_V3] {
        let mut spiral = abyss("123456789", 1);
        spiral["maxFloor"] = json!("Floor's 12-3");
        let mut floors = parse_nested(&spiral["floors"]).unwrap();
        floors[0]["levels"][0]["upBattle"]["monsters"][0]["name"] = json!("Enemy's name");
        spiral["floors"] = json!(floors.to_string());
        let mut theatre = combat("123456789", 1);
        let mut detail = parse_nested(&theatre["detail"]).unwrap();
        detail["rounds_data"][0]["avatars"][0]["name"] = json!("Hero's name");
        detail["rounds_data"][0]["buffs"][0]["name"] = json!("Hero's blessing");
        detail["rounds_data"][0]["buffs"][0]["level_effect"][0]["desc"] =
          json!("<color=#3399CC>Hero's power<br />50%</color>");
        theatre["detail"] = json!(detail.to_string());
        let mut wire: Value = serde_json::from_str(&snapshot(
          vec![],
          vec![spiral],
          vec![theatre],
          vec![challenge("123456789", 1, "Stage's name")],
        ))
        .unwrap();
        wire["version"] = json!(version);
        let records = validate_snapshot(&wire.to_string()).unwrap();
        let db = pool().await;
        let first = import_into_pool(&db, &records).await.unwrap();
        assert_eq!(first.spiral_abyss.inserted, 1);
        assert_eq!(first.role_combat.inserted, 1);
        assert_eq!(first.hard_challenge.inserted, 1);
        let exported: Value = serde_json::from_str(&export_from_pool(&db).await.unwrap()).unwrap();
        assert_eq!(exported["tables"], wire["tables"]);
        let second = import_into_pool(&db, &records).await.unwrap();
        assert_eq!(second.spiral_abyss.identical, 1);
        assert_eq!(second.role_combat.identical, 1);
        assert_eq!(second.hard_challenge.identical, 1);
      }
    });
  }

  /// 保留安全文字、颜色和换行，仍拒绝不支持的 HTML 与阵容外链。
  /// @since Beta v0.14.2
  #[test]
  fn text_and_unused_link_boundaries() {
    assert!(safe_text(&json!(
      "D's & E<color=#3399CCFF>50%<br /><color=#123456>测试</color></color>"
    )));
    for text in [
      "<img src=x onerror=alert(1)>",
      "<color=red>text</color>",
      "<br onload=x>",
      "{LINK#\" onclick=\"x}a{/LINK}",
      "</color>",
    ] {
      assert!(!safe_text(&json!(text)), "dangerous markup accepted");
    }
    assert!(safe_text(&json!("D's")));
    let mut row = combat("123456789", 1);
    let mut detail = parse_nested(&row["detail"]).unwrap();
    detail["lineup_link"] =
      json!("https://example.com/private?not_a_real_token=sensitive_sentinel");
    row["detail"] = json!(detail.to_string());
    assert_eq!(
      validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap_err(),
      UNSUPPORTED_LINEUP
    );
  }
}
