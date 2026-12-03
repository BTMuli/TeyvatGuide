//! 主窗口的手动同步和本机凭据命令：快照与已保存的密码不返回 WebView。
//! @since Beta v0.14.2

use crate::sync_credentials::{self, CredentialStatus};
use crate::sync_data::{
  SyncConflictBaselines, SyncImportStats, adopt_sync_snapshot_internal,
  export_sync_snapshot_internal, import_sync_snapshot_internal,
};
use crate::sync_webdav::{
  PublishCheck, PublishOutcome, SnapshotSource, check_publish as check_remote_publish,
  download_snapshot_with_source, upload_snapshot,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{Manager, Runtime, State, WebviewWindow, async_runtime, generate_handler, plugin};
use tauri_plugin_sql::DbInstances;
use tokio::sync::Mutex;
use zeroize::Zeroizing;

static SYNC_OPERATION: Mutex<()> = Mutex::const_new(());
const SYNC_BUSY: &str = "SYNC_BUSY：已有同步或凭据操作进行中";
const SNAPSHOT_CHANGED: &str = "SYNC_SNAPSHOT_CHANGED：快照内容已变化，请重新拉取并确认。";

/// 单次操作的连接信息。不传密码时只允许使用匹配当前目录和账号的本机凭据。
/// @since Beta v0.14.2
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Connection {
  address: String,
  username: String,
  password: Option<String>,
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
  Credential,
}

/// 同步命令与应用主窗口绑定，非主窗口和其他平台均不能调用。
/// @since Beta v0.14.2
fn permits_sync(os: &str, window_label: &str, action: SyncAction) -> bool {
  window_label == "TeyvatGuide"
    && match action {
      SyncAction::Publish | SyncAction::CheckPublish => matches!(os, "windows" | "macos"),
      SyncAction::Pull | SyncAction::Credential => matches!(os, "windows" | "macos"),
    }
}

/// 由后端解析密码存储的固定路径，不采信窗口传入的文件路径。
/// @since Beta v0.14.2
fn credential_path<R: Runtime>(window: &WebviewWindow<R>) -> Result<PathBuf, &'static str> {
  window
    .path()
    .app_local_data_dir()
    .map(|directory| directory.join(sync_credentials::FILE_NAME))
    .map_err(|_| sync_credentials::STORAGE_UNAVAILABLE)
}

/// 操作系统密钥库和本机文件 I/O 不占用异步执行线程。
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

/// 只读查询本机凭据状态；不暴露已保存密码。
/// @since Beta v0.14.2
#[tauri::command]
async fn credential_status<R: Runtime>(
  window: WebviewWindow<R>,
) -> Result<CredentialStatus, String> {
  check_credential_permission(&window)?;
  let path = credential_path(&window)?;
  credential_task(move || Ok(sync_credentials::status(&path))).await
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
  let path = credential_path(&window)?;
  let guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  credential_task(move || {
    let _guard = guard;
    sync_credentials::save(&path, address, username, &password, unsafe_http)
  })
  .await
}

/// 删除本机密码文件和专用硬件密钥；不访问 WebDAV 服务器。
/// @since Beta v0.14.2
#[tauri::command]
async fn forget_credential<R: Runtime>(window: WebviewWindow<R>) -> Result<(), String> {
  check_credential_permission(&window)?;
  let path = credential_path(&window)?;
  let guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  credential_task(move || {
    let _guard = guard;
    sync_credentials::forget(&path)
  })
  .await
}

/// 显式输入优先；否则按完整目录及账号检查并解锁，不把密码返回前端。
/// @since Beta v0.14.2
async fn resolve_password<R: Runtime>(
  window: &WebviewWindow<R>,
  address: &str,
  username: &str,
  password: Option<String>,
  unsafe_http: bool,
) -> Result<String, String> {
  if let Some(password) = password {
    return Ok(password);
  }
  let path = credential_path(window)?;
  let (address, username) = (address.to_owned(), username.to_owned());
  credential_task(move || sync_credentials::load(&path, &address, &username, unsafe_http)).await
}

/// Windows 和 macOS 主窗口发布；从连接预检到返回已验证的发布结果，整段操作互斥。
/// @since Beta v0.14.2
#[tauri::command]
async fn publish<R: Runtime>(
  window: WebviewWindow<R>,
  db_instances: State<'_, DbInstances>,
  connection: Connection,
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
    connection.unsafe_http,
  )
  .await?;
  upload_snapshot(
    &connection.address,
    connection.username,
    password,
    connection.use_proxy,
    connection.unsafe_http,
    export_sync_snapshot_internal(&db_instances),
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
  let _guard = SYNC_OPERATION.try_lock().map_err(|_| SYNC_BUSY)?;
  let password = resolve_password(
    &window,
    &connection.address,
    &connection.username,
    connection.password,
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
  let stats = if let Some(adoption) = adoption {
    if !downloaded.source.matches(snapshot_id.as_deref().unwrap_or(""), &adoption.sha256) {
      return Err(SNAPSHOT_CHANGED.into());
    }
    adopt_sync_snapshot_internal(&db_instances, &downloaded.snapshot, &adoption.conflict_baselines)
      .await?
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
      pull,
      credential_status,
      save_credential,
      forget_credential
    ])
    .build()
}

#[cfg(test)]
mod tests {
  use super::*;

  /// 缺省或 null 不触发采用，采用参数不能夹带祈愿、任意表或记录内容。
  /// @since Beta v0.14.2
  #[test]
  fn adoption_requires_explicit_challenge_types() {
    let none = serde_json::from_value::<Option<AdoptionRequest>>(serde_json::Value::Null).unwrap();
    assert!(none.is_none());
    let digest = "a".repeat(64);
    let request = serde_json::from_value::<AdoptionRequest>(serde_json::json!({
      "sha256": digest,
      "conflictBaselines": {"SpiralAbyss": digest}
    }))
    .unwrap();
    assert_eq!(request.conflict_baselines.len(), 1);
    for table in ["GachaRecords", "UserAccount", "Unknown"] {
      let baselines = serde_json::Map::from_iter([(table.to_owned(), serde_json::json!(digest))]);
      let invalid = serde_json::json!({"sha256": digest, "conflictBaselines": baselines});
      assert!(serde_json::from_value::<AdoptionRequest>(invalid).is_err());
    }
    assert!(
      serde_json::from_value::<AdoptionRequest>(serde_json::json!({
        "sha256": digest,
        "conflictBaselines": {"SpiralAbyss": digest},
        "records": []
      }))
      .is_err()
    );
  }

  /// Windows 和 macOS 主窗口均可双向同步，其他平台和子窗口仍不可调用。
  /// @since Beta v0.14.2
  #[test]
  fn sync_actions_keep_the_platform_and_window_boundary() {
    for (os, publish, pull) in [
      ("windows", true, true),
      ("macos", true, true),
      ("linux", false, false),
      ("android", false, false),
      ("ios", false, false),
      ("", false, false),
    ] {
      assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::Publish), publish);
      assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::CheckPublish), publish);
      assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::Pull), pull);
      assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::Credential), pull);
      for label in ["Sub_window", "mhy_client", "Dev_JSON", "", "teyvatguide"] {
        assert!(!permits_sync(os, label, SyncAction::Publish));
        assert!(!permits_sync(os, label, SyncAction::CheckPublish));
        assert!(!permits_sync(os, label, SyncAction::Pull));
        assert!(!permits_sync(os, label, SyncAction::Credential));
      }
    }
  }
}
