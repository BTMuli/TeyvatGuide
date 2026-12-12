//! WebDAV 目录扫描和连接状态判断。
//! @since Beta v0.14.2

use super::super::data::validate_snapshot_for_directory;
use super::initial::PROBE_FILE;
use super::listing::{DirectoryEntry, DirectoryListing, recognized_history_ids};
use super::snapshot::{parse_metadata, verified_snapshot, verify_history_manifest};
use super::transport::{Webdav, create_webdav, unique_filename_id};
use super::{
  AUTH, CURRENT_FILE, CURRENT_INVALID_MESSAGE, CURRENT_READY, DIRECTORY_CHANGED,
  DIRECTORY_UNSUPPORTED, DirectoryScan, DirectoryScanKind, INTEGRITY, INVALID_METADATA,
  OPERATION_TIMEOUT, PublishExpectation, RESPONSE_TOO_LARGE, SyncResult, TIMEOUT,
  VERSION_UNSUPPORTED,
};
use tokio::time::timeout;

/// 仅用于内部区分列表不可用、响应不完整与网络错误。
/// @since Beta v0.14.2
pub(super) enum DirectoryListingError {
  Unsupported,
  Invalid,
  ChildrenForbidden,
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
    .map_err(|error| match error {
      DirectoryListingError::ChildrenForbidden => {
        "WEBDAV_LIST_FORBIDDEN：无法浏览子目录。可手动填写路径并确认，再按快照 ID 拉取。"
      }
      other => directory_listing_error_static(other),
    })?;
  Ok(listing.directories)
}

/// 标准模式校验 current，兼容模式只检查历史目录，不将排列顺序当作最新指针。
/// @since Beta v0.14.2
pub(crate) async fn scan_directory(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  compatibility_mode: bool,
) -> Result<DirectoryScan, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_owned)?;
  timeout(OPERATION_TIMEOUT, async {
    if compatibility_mode {
      scan_history_directory(&webdav).await
    } else {
      scan_directory_inner(&webdav).await
    }
  })
  .await
  .map_err(|_| TIMEOUT.to_owned())?
  .map_err(str::to_owned)
}

/// 枚举受限时只确认目录本身可读，不将未知内容视为空目录。
/// @since Beta v0.14.2
async fn history_listing(webdav: &Webdav) -> SyncResult<Option<DirectoryListing>> {
  match webdav.list_depth_one().await {
    Ok(listing) => Ok(Some(listing)),
    Err(DirectoryListingError::ChildrenForbidden) => {
      // 第一步验证的地址可能是父目录。必须重新确认所选目录本身可读。
      webdav.list_depth(false).await.map_err(directory_listing_error_static)?;
      Ok(None)
    }
    Err(DirectoryListingError::Unsupported | DirectoryListingError::Invalid) => Ok(None),
    Err(DirectoryListingError::Fixed(error)) => Err(error),
  }
}

/// 只允许向空目录或仅含受控历史文件的目录追加，独立核对列表可能遗漏的标准文件。
/// @since Beta v0.14.2
async fn can_append(webdav: &Webdav, entries: &[DirectoryEntry]) -> SyncResult<bool> {
  Ok(
    entries.iter().all(|entry| {
      !entry.collection && entry.selectable && unique_filename_id(&entry.name).is_some()
    }) && !webdav.file_exists(CURRENT_FILE).await?
      && !webdav.file_exists(PROBE_FILE).await?,
  )
}

/// 发布时在导出前和写入前复检，任一标准文件探测失败都必须中止上传。
/// @since Beta v0.14.2
pub(super) async fn check_append_directory(webdav: &Webdav) -> SyncResult<()> {
  let listing = history_listing(webdav).await?.ok_or(DIRECTORY_CHANGED)?;
  if !can_append(webdav, &listing.entries).await? {
    return Err(DIRECTORY_CHANGED);
  }
  Ok(())
}

/// 扫描时标准文件的权限只影响追加，不能阻断独立历史的选择与拉取。
/// @since Beta v0.14.2
async fn scan_history_directory(webdav: &Webdav) -> SyncResult<DirectoryScan> {
  let listing = history_listing(webdav).await?;
  let entries = listing.as_ref().map(|list| list.entries.as_slice());
  let (kind, publish_expectation, message) = match entries {
    None => {
      (DirectoryScanKind::Unverified, None, "无法完整列出目录。可按快照 ID 拉取，暂不能上传。")
    }
    Some(items) => match can_append(webdav, items).await {
      Err(_) => (
        DirectoryScanKind::Unverified,
        None,
        "无法确认目录是否可追加。仍可选择历史快照或按 ID 拉取。",
      ),
      Ok(false) => (
        DirectoryScanKind::Foreign,
        None,
        "目录包含标准同步文件或其他内容。请为兼容模式选择独立空目录。",
      ),
      Ok(true) if items.is_empty() => {
        (DirectoryScanKind::Empty, Some(PublishExpectation::Append {}), "可以上传第一份历史快照。")
      }
      Ok(true) => (
        DirectoryScanKind::History,
        Some(PublishExpectation::Append {}),
        "每次上传都会新增一份历史快照。",
      ),
    },
  };
  Ok(DirectoryScan {
    kind,
    snapshot_id: None,
    snapshot_sha256: None,
    history_verified: false,
    history_ids: recognized_history_ids(entries.unwrap_or_default(), None),
    history_listed: listing.is_some(),
    publish_expectation,
    can_pull: false,
    message: message.to_owned(),
  })
}

/// 目录列表错误的固定字符串映射。
/// @since Beta v0.14.2
pub(super) fn directory_listing_error_static(error: DirectoryListingError) -> &'static str {
  match error {
    DirectoryListingError::Unsupported | DirectoryListingError::Invalid => DIRECTORY_UNSUPPORTED,
    DirectoryListingError::ChildrenForbidden => AUTH,
    DirectoryListingError::Fixed(error) => error,
  }
}

/// 有当前指针时目录列表仅用于展示；缺少指针时先确认目录是否可供历史恢复。
/// @since Beta v0.14.2
async fn scan_directory_inner(webdav: &Webdav) -> SyncResult<DirectoryScan> {
  let mut current_invalid = false;
  let current = match webdav.get_for_scan(CURRENT_FILE).await {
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

  let listing = if current_invalid || current_metadata.is_some() {
    webdav.list_depth_one().await.ok()
  } else {
    history_listing(webdav).await?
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
        reasons.push("缺少有效的强 ETag，可在连接页开启兼容模式并换用独立空目录");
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
    && let Some(expectation) =
      match super::initial::initial_expectation(webdav, &listing.entries).await {
        Ok(expectation) => expectation,
        // 探针只决定是否能续传。已有历史可供独立验证时，保留只读恢复入口。
        Err(_) if !history_ids.is_empty() => None,
        Err(error) => return Err(error),
      }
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
