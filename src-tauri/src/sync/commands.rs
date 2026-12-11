//! 主窗口的手动同步和本机凭据命令：快照与已保存的密码不返回 WebView。
//! @since Beta v0.14.2

use super::credentials as sync_credentials;
use super::credentials::CredentialStatus;
use super::data::{
  MAX_CONFLICT_DETAILS, SyncAdoptionDecision, SyncAdoptionPolicy, SyncAdoptionRecord,
  SyncChallengeTable, SyncConflictBaselines, SyncConflictKey, SyncImportStats,
  adopt_sync_snapshot_with_policy_internal, export_sync_snapshot_prepared_internal,
  import_sync_snapshot_internal,
};
use super::webdav::{
  DirectoryScan, PublishCheck, PublishOutcome, SnapshotSource, SnapshotSummary,
  check_publish as check_remote_publish, download_snapshot_with_source,
  list_directories as list_remote_directories, scan_directory as scan_remote_directory,
  snapshot_summaries as summarize_remote_snapshots, test_connection as test_webdav_connection,
  upload_snapshot_checked_prepared,
};
use serde::{Deserialize, Serialize};
use tauri::{Manager, Runtime, State, WebviewWindow, async_runtime, generate_handler, plugin};
use tauri_plugin_sql::DbInstances;
use tokio::sync::Mutex;
use zeroize::Zeroizing;

static SYNC_OPERATION: Mutex<()> = Mutex::const_new(());
const SYNC_BUSY: &str = "SYNC_BUSY：已有同步或凭据操作进行中";
const INVALID_ADOPTION: &str = "SYNC_INVALID：冲突处理选择无效，请重新拉取并确认。";
const SNAPSHOT_CHANGED: &str = "SYNC_SNAPSHOT_CHANGED：快照内容已变化，请重新拉取并确认。";

/// 单次操作的连接信息；本机凭据仅用于同账号的已存地址范围及其子目录。
/// @since Beta v0.14.2
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Connection {
  address: String,
  username: String,
  password: Option<String>,
  #[serde(default)]
  credential_session: Option<String>,
  use_proxy: bool,
  unsafe_http: bool,
}

/// 只有明确采用时才携带；记录内容仍按原 ID 从 WebDAV 重新读取。
/// @since Beta v0.14.2
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdoptionRequest {
  sha256: String,
  conflict_baselines: SyncConflictBaselines,
  #[serde(default)]
  conflict_records: Vec<AdoptionRecordRequest>,
}

/// 逐条请求只接受稳定键、本机行指纹及明确选择，不接受记录内容。
/// @since Beta v0.14.2
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdoptionRecordRequest {
  table: SyncChallengeTable,
  uid: String,
  id: String,
  record_baseline: String,
  decision: SyncAdoptionDecision,
}

/// 摘要使用 64 位 ASCII 十六进制编码。
/// @since Beta v0.14.2
fn valid_adoption_digest(value: &str) -> bool {
  value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl AdoptionRequest {
  /// 在访问远程快照前拒绝空请求、异常标识、重复键和与整表默认相同的冗余选择。
  /// @since Beta v0.14.2
  fn into_policy(self) -> Result<(String, SyncAdoptionPolicy), &'static str> {
    if !valid_adoption_digest(&self.sha256)
      || (self.conflict_baselines.is_empty() && self.conflict_records.is_empty())
      || self.conflict_records.len() > MAX_CONFLICT_DETAILS
      || self.conflict_baselines.values().any(|value| !valid_adoption_digest(value))
    {
      return Err(INVALID_ADOPTION);
    }
    let mut policy =
      SyncAdoptionPolicy { bulk_baselines: self.conflict_baselines, ..Default::default() };
    for record in self.conflict_records {
      let adopt_by_default = policy.bulk_baselines.contains_key(&record.table);
      if record.uid.is_empty()
        || record.uid.len() > 20
        || !record.uid.bytes().all(|byte| byte.is_ascii_digit())
        || record.id.len() > 10
        || !record
          .id
          .parse::<u32>()
          .is_ok_and(|id| id <= 1_000_000_000 && id.to_string() == record.id)
        || !valid_adoption_digest(&record.record_baseline)
        || (record.decision == SyncAdoptionDecision::AdoptSnapshot) == adopt_by_default
      {
        return Err(INVALID_ADOPTION);
      }
      let key = SyncConflictKey { table: record.table, uid: record.uid, id: record.id };
      let value =
        SyncAdoptionRecord { baseline: record.record_baseline, decision: record.decision };
      if policy.records.insert(key, value).is_some() {
        return Err(INVALID_ADOPTION);
      }
    }
    Ok((self.sha256, policy))
  }
}

/// 普通拉取与明确采用共用的结果，来源绑定本次已校验的实际快照。
/// @since Beta v0.14.2
#[derive(Serialize)]
struct PullOutcome {
  #[serde(flatten)]
  stats: SyncImportStats,
  source: SnapshotSource,
}

/// Windows 和 macOS 主窗口支持发布、核对、拉取和本机凭据操作。
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
enum SyncAction {
  Publish,
  CheckPublish,
  Pull,
  TestConnection,
  DirectoryRead,
  Credential,
}

/// 同步命令与应用主窗口绑定，非主窗口和其他平台均不能调用。
/// @since Beta v0.14.2
fn permits_sync(os: &str, window_label: &str, action: SyncAction) -> bool {
  window_label == "TeyvatGuide"
    && match action {
      SyncAction::Publish | SyncAction::CheckPublish => matches!(os, "windows" | "macos"),
      SyncAction::Pull
      | SyncAction::TestConnection
      | SyncAction::DirectoryRead
      | SyncAction::Credential => {
        matches!(os, "windows" | "macos")
      }
    }
}

/// 从可信应用配置选择系统凭据命名空间，不采信窗口传入的存储位置。
/// @since Beta v0.14.2
fn credential_service<R: Runtime>(window: &WebviewWindow<R>) -> String {
  window.app_handle().config().identifier.clone()
}

/// 操作系统密钥库 I/O 不占用异步执行线程。
/// @since Beta v0.14.2
async fn credential_task<T: Send + 'static>(
  operation: impl FnOnce() -> Result<T, &'static str> + Send + 'static,
) -> Result<T, String> {
  async_runtime::spawn_blocking(operation)
    .await
    .map_err(|_| sync_credentials::STORAGE_UNAVAILABLE)?
    .map_err(str::to_owned)
}

/// 沿用同步主窗口边界控制凭据操作，包括只读的状态查询。
/// @since Beta v0.14.2
fn check_credential_permission<R: Runtime>(window: &WebviewWindow<R>) -> Result<(), &'static str> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::Credential) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口操作本机密码");
  }
  Ok(())
}

/// 开始主窗口的短期凭据读取会话；只生成不透明 token，不读取系统密码。
/// @since Beta v0.14.2
#[tauri::command]
async fn begin_credential_session<R: Runtime>(window: WebviewWindow<R>) -> Result<String, String> {
  check_credential_permission(&window)?;
  let service = credential_service(&window);
  Ok(sync_credentials::begin(&service))
}

/// 结束主窗口的短期凭据读取会话，不占用同步互斥锁。
/// @since Beta v0.14.2
#[tauri::command]
async fn end_credential_session<R: Runtime>(
  window: WebviewWindow<R>,
  session_id: String,
) -> Result<(), String> {
  check_credential_permission(&window)?;
  let service = credential_service(&window);
  sync_credentials::end(&service, &session_id);
  Ok(())
}

/// 只读查询本机凭据状态；不暴露已保存密码。
/// @since Beta v0.14.2
#[tauri::command]
async fn credential_status<R: Runtime>(
  window: WebviewWindow<R>,
) -> Result<CredentialStatus, String> {
  check_credential_permission(&window)?;
  let service = credential_service(&window);
  credential_task(move || Ok(sync_credentials::status(&service))).await
}

/// 明确请求后才保存密码，和拉取、上传及忘记操作互斥。
/// @since Beta v0.14.2
#[tauri::command]
async fn save_credential<R: Runtime>(
  window: WebviewWindow<R>,
  address: String,
  username: String,
  password: String,
  unsafe_http: bool,
) -> Result<(), String> {
  let password = Zeroizing::new(password);
  check_credential_permission(&window)?;
  let service = credential_service(&window);
  let guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  credential_task(move || {
    let _guard = guard;
    sync_credentials::save(&service, address, username, &password, unsafe_http)
  })
  .await
}

/// 删除本应用的系统凭据项；不访问 WebDAV 服务器。
/// @since Beta v0.14.2
#[tauri::command]
async fn forget_credential<R: Runtime>(window: WebviewWindow<R>) -> Result<(), String> {
  check_credential_permission(&window)?;
  let service = credential_service(&window);
  let guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  credential_task(move || {
    let _guard = guard;
    sync_credentials::forget(&service)
  })
  .await
}

/// 显式输入优先；否则按当前平台和读取会话策略解锁，不把密码返回前端。
/// @since Beta v0.14.2
async fn resolve_password<R: Runtime>(
  window: &WebviewWindow<R>,
  address: &str,
  username: &str,
  password: Option<String>,
  credential_session: Option<String>,
  unsafe_http: bool,
) -> Result<String, String> {
  if let Some(password) = password {
    return Ok(password);
  }
  let service = credential_service(window);
  let (address, username) = (address.to_owned(), username.to_owned());
  if let Some(token) = credential_session {
    let service_for_read = service.clone();
    let token_for_read = token.clone();
    let result = credential_task(move || {
      sync_credentials::load_for_read_session(&service, &address, &username, unsafe_http, &token)
    })
    .await?;
    return sync_credentials::finish(&service_for_read, &token_for_read, result)
      .map_err(str::to_owned);
  }
  credential_task(move || sync_credentials::load(&service, &address, &username, unsafe_http)).await
}

/// Windows 和 macOS 主窗口发布；从连接预检到返回已验证的发布结果，整段操作互斥。
/// @since Beta v0.14.2
#[tauri::command]
async fn publish<R: Runtime>(
  window: WebviewWindow<R>,
  db_instances: State<'_, DbInstances>,
  connection: Connection,
  expected_empty: Option<bool>,
) -> Result<PublishOutcome, String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::Publish) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口上传记录".into());
  }
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  upload_snapshot_checked_prepared(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
    expected_empty.unwrap_or(false),
    export_sync_snapshot_prepared_internal(&db_instances),
  )
  .await
}

/// Windows 和 macOS 主窗口只读核对发布；沿用同步互斥锁和连接授权，不操作数据库。
/// @since Beta v0.14.2
#[tauri::command]
async fn check_publish<R: Runtime>(
  window: WebviewWindow<R>,
  connection: Connection,
  snapshot_id: String,
) -> Result<PublishCheck, String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::CheckPublish) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口核对发布结果".into());
  }
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  check_remote_publish(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
    snapshot_id,
  )
  .await
}

/// Windows 和 macOS 主窗口只读测试 WebDAV 目录、网络和账号密码；不写入远程内容。
/// @since Beta v0.14.2
#[tauri::command]
async fn test_connection<R: Runtime>(
  window: WebviewWindow<R>,
  connection: Connection,
) -> Result<(), String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::TestConnection) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口测试 WebDAV 连接".into());
  }
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  test_webdav_connection(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
  )
  .await
  .map_err(str::to_owned)
}

/// 只返回已验证为目标直接子项的目录名。
/// @since Beta v0.14.2
#[derive(Serialize)]
struct DirectoryChildren {
  directories: Vec<String>,
}

/// 只读浏览主窗口授权范围内的 WebDAV 子目录，不返回文件或凭据。
/// @since Beta v0.14.2
#[tauri::command]
async fn list_directories<R: Runtime>(
  window: WebviewWindow<R>,
  connection: Connection,
) -> Result<DirectoryChildren, String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::DirectoryRead) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口浏览同步目录".into());
  }
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  let directories = list_remote_directories(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
  )
  .await?;
  Ok(DirectoryChildren { directories })
}

/// 只读检查目录、快照格式和完整性；不初始化目录，也不访问本机数据库。
/// @since Beta v0.14.2
#[tauri::command]
async fn scan_directory<R: Runtime>(
  window: WebviewWindow<R>,
  connection: Connection,
) -> Result<DirectoryScan, String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::DirectoryRead) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口检查同步目录".into());
  }
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  scan_remote_directory(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
  )
  .await
}

/// 只读返回历史快照概要；单个快照失败时由 WebDAV 层保留其他 ID 的结果。
/// @since Beta v0.14.2
#[tauri::command]
async fn snapshot_summaries<R: Runtime>(
  window: WebviewWindow<R>,
  connection: Connection,
  snapshot_ids: Vec<String>,
) -> Result<Vec<SnapshotSummary>, String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::DirectoryRead) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口读取历史快照概要".into());
  }
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  summarize_remote_snapshots(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
    snapshot_ids,
  )
  .await
}

/// 普通拉取只补缺；明确采用须绑定所查看的历史内容和本机冲突基线。
/// @since Beta v0.14.2
#[tauri::command]
async fn pull<R: Runtime>(
  window: WebviewWindow<R>,
  db_instances: State<'_, DbInstances>,
  connection: Connection,
  snapshot_id: Option<String>,
  adoption: Option<AdoptionRequest>,
) -> Result<PullOutcome, String> {
  if !permits_sync(std::env::consts::OS, window.label(), SyncAction::Pull) {
    return Err("SYNC_NOT_ALLOWED：只允许在 Windows 或 macOS 主窗口拉取记录".into());
  }
  if adoption.is_some() && snapshot_id.is_none() {
    return Err(SNAPSHOT_CHANGED.into());
  }
  let adoption = adoption.map(AdoptionRequest::into_policy).transpose()?;
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
    connection.credential_session,
    connection.unsafe_http,
  )
  .await?;
  let downloaded = download_snapshot_with_source(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
    snapshot_id.clone(),
  )
  .await?;
  let stats = if let Some((sha256, policy)) = adoption {
    if !downloaded.source.matches(snapshot_id.as_deref().unwrap_or(""), &sha256) {
      return Err(SNAPSHOT_CHANGED.into());
    }
    adopt_sync_snapshot_with_policy_internal(&db_instances, &downloaded.snapshot, &policy).await?
  } else {
    import_sync_snapshot_internal(&db_instances, &downloaded.snapshot).await?
  };
  Ok(PullOutcome { stats, source: downloaded.source })
}

/// 使用独立插件权限；仅本地主窗口获得调用权限，不改变普通应用命令的授权方式。
/// @since Beta v0.14.2
pub(crate) fn init<R: Runtime>() -> plugin::TauriPlugin<R> {
  plugin::Builder::new("record-sync")
    .invoke_handler(generate_handler![
      publish,
      check_publish,
      test_connection,
      list_directories,
      scan_directory,
      snapshot_summaries,
      pull,
      credential_status,
      save_credential,
      forget_credential,
      begin_credential_session,
      end_credential_session
    ])
    .build()
}

#[cfg(test)]
#[path = "../../tests/record_sync/commands.rs"]
mod tests;
