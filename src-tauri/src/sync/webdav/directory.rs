//! WebDAV 目录扫描和连接状态判断。
//! @since Beta v0.14.2

use super::super::data::validate_snapshot_for_directory;
use super::listing::recognized_history_ids;
use super::snapshot::{parse_metadata, verified_snapshot, verify_history_manifest};
use super::transport::{Webdav, create_webdav};
use super::{
  CURRENT_FILE, CURRENT_INVALID_MESSAGE, CURRENT_READY, DIRECTORY_UNSUPPORTED, DirectoryScan,
  DirectoryScanKind, INTEGRITY, INVALID_METADATA, MAX_METADATA_BYTES, OPERATION_TIMEOUT,
  PublishExpectation, RESPONSE_TOO_LARGE, SyncResult, TIMEOUT, VERSION_UNSUPPORTED,
};
use tokio::time::timeout;

/// 仅用于内部区分列表不可用、响应不完整与网络错误。
/// @since Beta v0.14.2
pub(super) enum DirectoryListingError {
  Unsupported,
  Invalid,
  Fixed(&'static str),
}

/// 只读测试目标目录：创建短期客户端并检查目录的 PROPFIND 响应。
///
/// 仅完整的 Depth 0 目录列表响应可视为连接成功；其他状态映射为脱敏错误。
///
/// @since Beta v0.14.2
pub(crate) async fn test_connection(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
) -> SyncResult<()> {
  let webdav = create_webdav(address, username, password, use_proxy, unsafe_http)?;
  timeout(OPERATION_TIMEOUT, webdav.list_depth(false))
    .await
    .map_err(|_| TIMEOUT)?
    .map_err(directory_listing_error_static)
    .map(|_| ())
}

/// 只返回目标目录的直接子目录名称；列表不完整时不会伪造空结果。
/// @since Beta v0.14.2
pub(crate) async fn list_directories(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
) -> Result<Vec<String>, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_owned)?;
  let listing = timeout(OPERATION_TIMEOUT, webdav.list_depth_one())
    .await
    .map_err(|_| TIMEOUT.to_owned())?
    .map_err(directory_listing_error)?;
  Ok(listing.directories)
}

/// 读取 current、完整校验快照业务结构，并以只读列表推断目录状态。
/// @since Beta v0.14.2
pub(crate) async fn scan_directory(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
) -> Result<DirectoryScan, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_owned)?;
  timeout(OPERATION_TIMEOUT, scan_directory_inner(&webdav))
    .await
    .map_err(|_| TIMEOUT.to_owned())?
    .map_err(str::to_owned)
}

/// 把目录列表内部状态转换成直接列表命令的脱敏错误。
/// @since Beta v0.14.2
fn directory_listing_error(error: DirectoryListingError) -> String {
  directory_listing_error_static(error).to_owned()
}

/// 目录列表错误的固定字符串映射。
/// @since Beta v0.14.2
pub(super) fn directory_listing_error_static(error: DirectoryListingError) -> &'static str {
  match error {
    DirectoryListingError::Unsupported | DirectoryListingError::Invalid => DIRECTORY_UNSUPPORTED,
    DirectoryListingError::Fixed(error) => error,
  }
}

/// 目录扫描只在无法证明 current 有效时忽略可选列表失败；已验证 current 或无 current
/// 时，认证、网络和目录错误仍按固定错误返回。
/// @since Beta v0.14.2
async fn scan_directory_inner(webdav: &Webdav) -> SyncResult<DirectoryScan> {
  let mut current_invalid = false;
  let current = match webdav.get(CURRENT_FILE, MAX_METADATA_BYTES).await {
    Ok(current) => current,
    Err(RESPONSE_TOO_LARGE) => {
      current_invalid = true;
      None
    }
    Err(error) => return Err(error),
  };
  let mut current_metadata = None;
  let mut current_snapshot_id = None;
  let mut current_etag = None;

  if let Some(resource) = current {
    match parse_metadata(&resource.bytes, None) {
      Ok(metadata) => {
        current_snapshot_id = Some(metadata.snapshot_id.clone());
        let snapshot = match verified_snapshot(webdav, &metadata).await {
          Ok(snapshot) => Some(snapshot),
          Err(error) if is_invalid_current_error(error) => {
            current_invalid = true;
            None
          }
          Err(error) => return Err(error),
        };
        if let Some(snapshot) = snapshot {
          if validate_snapshot_for_directory(&snapshot) {
            current_etag = resource.etag;
            current_metadata = Some(metadata);
          } else {
            current_invalid = true;
          }
        }
      }
      Err(_) => current_invalid = true,
    }
  }

  let listing = match webdav.list_depth_one().await {
    Ok(listing) => Some(listing),
    Err(DirectoryListingError::Unsupported | DirectoryListingError::Invalid) => None,
    Err(DirectoryListingError::Fixed(_)) if current_invalid || current_metadata.is_some() => None,
    Err(DirectoryListingError::Fixed(error)) => return Err(error),
  };
  let history_listed = listing.is_some();
  let history_ids = listing
    .as_ref()
    .map(|listing| {
      recognized_history_ids(
        &listing.entries,
        current_metadata.as_ref().map(|meta| meta.snapshot_id.as_str()),
      )
    })
    .unwrap_or_default();

  if current_invalid {
    return Ok(DirectoryScan {
      kind: DirectoryScanKind::Invalid,
      snapshot_id: current_snapshot_id,
      snapshot_sha256: None,
      history_verified: false,
      history_ids,
      history_listed,
      publish_expectation: None,
      can_pull: false,
      message: CURRENT_INVALID_MESSAGE.to_owned(),
    });
  }

  if let Some(metadata) = current_metadata {
    let history_verified = match verify_history_manifest(webdav, &metadata).await {
      Ok(()) => true,
      Err(_) => false,
    };
    let etag_available = current_etag.is_some();
    let can_publish = etag_available && history_verified;
    let message = if can_publish {
      CURRENT_READY.to_owned()
    } else {
      let mut reasons = Vec::new();
      if !etag_available {
        reasons.push("强 ETag 缺失或无效");
      }
      if !history_verified {
        reasons.push("独立历史清单缺失、损坏或不匹配");
      }
      format!("当前快照有效，可以拉取；不能安全上传：{}。", reasons.join("；"))
    };
    return Ok(DirectoryScan {
      kind: DirectoryScanKind::Ready,
      snapshot_id: Some(metadata.snapshot_id.clone()),
      snapshot_sha256: Some(metadata.sha256.clone()),
      history_verified,
      history_ids,
      history_listed,
      publish_expectation: can_publish.then(|| PublishExpectation::Existing {
        snapshot_id: metadata.snapshot_id,
        sha256: metadata.sha256,
      }),
      can_pull: true,
      message,
    });
  }

  if let Some(listing) = &listing
    && let Some(expectation) = super::initial::initial_expectation(webdav, &listing.entries).await?
  {
    let (kind, message) = if listing.entries.is_empty() {
      (DirectoryScanKind::Empty, "目录为空，可以首次上传。")
    } else if matches!(expectation, PublishExpectation::Resume { .. }) {
      (DirectoryScanKind::Retry, "发现中断的快照，仅当本机导出内容完全一致时才能继续上传。")
    } else {
      (DirectoryScanKind::Retry, "目录仅含已验证的同步探针，可以重试首次上传。")
    };
    return Ok(DirectoryScan {
      kind,
      snapshot_id: None,
      snapshot_sha256: None,
      history_verified: false,
      history_ids,
      history_listed,
      publish_expectation: Some(expectation),
      can_pull: false,
      message: message.to_owned(),
    });
  }
  match listing {
    Some(_) => {
      let history_only = !history_ids.is_empty();
      Ok(DirectoryScan {
        kind: if history_only { DirectoryScanKind::History } else { DirectoryScanKind::Foreign },
        snapshot_id: None,
        snapshot_sha256: None,
        history_verified: false,
        history_ids,
        history_listed,
        publish_expectation: None,
        can_pull: false,
        message: if history_only {
          "发现历史快照候选，但没有当前快照；可按历史 ID 恢复，不能自动上传。".to_owned()
        } else {
          "目录中存在无法识别的远程对象，不能安全上传或自动拉取。".to_owned()
        },
      })
    }
    None => Ok(DirectoryScan {
      kind: DirectoryScanKind::Unverified,
      snapshot_id: None,
      snapshot_sha256: None,
      history_verified: false,
      history_ids,
      history_listed,
      publish_expectation: None,
      can_pull: false,
      message: "无法证明目录列表完整，不能判断为空或安全上传。".to_owned(),
    }),
  }
}

/// 将 transport 层错误与已确认的 current 内容损坏区分开。
/// @since Beta v0.14.2
fn is_invalid_current_error(error: &'static str) -> bool {
  matches!(error, INTEGRITY | INVALID_METADATA | VERSION_UNSUPPORTED | RESPONSE_TOO_LARGE)
}
