//! WebDAV 两阶段历史写入、条件发布和上传入口。
//! @since Beta v0.14.2

use super::super::data::{BusinessFingerprint, PreparedSnapshot, validate_snapshot_fingerprint};
use super::directory::{
  DirectoryListingError, check_append_directory, directory_listing_error_static,
};
use super::initial::{initial_expectation, probe_conditions};
use super::snapshot::{
  digest, manifest_filename, parse_metadata, parse_snapshot_id, snapshot_filename,
  validate_payload_version, verified_snapshot, verify_history_manifest,
};
use super::transport::{Webdav, create_webdav, put_succeeded};
use super::{
  CURRENT_FILE, CurrentIssue, DIRECTORY_CHANGED, INTEGRITY, INVALID_METADATA,
  MANIFEST_FORMAT_VERSION, MAX_METADATA_BYTES, MAX_SNAPSHOT_BYTES, OBJECT_EXISTS,
  OPERATION_TIMEOUT, PublishExpectation, PublishOutcome, SnapshotMetadata, SyncResult, TIMEOUT,
  TOO_LARGE, UNSUPPORTED,
};
use reqwest::{
  StatusCode,
  header::{HeaderValue, IF_MATCH, IF_NONE_MATCH},
};
use std::future::Future;
use tokio::time::{Instant, timeout_at};
use uuid::Uuid;

/// 已完成安全预检的 current；只在业务去重分支中携带业务指纹。
/// @since Beta v0.14.2
struct PreflightPublish {
  previous_etag: Option<HeaderValue>,
  current_metadata: Option<SnapshotMetadata>,
  current_fingerprint: Option<BusinessFingerprint>,
}

/// 内容未变或仅追加历史时已完成，其余情况还需条件发布 current。
/// @since Beta v0.14.2
enum PublishPlan {
  Complete(PublishOutcome),
  Upload { previous_etag: Option<HeaderValue>, metadata: SnapshotMetadata, pointer: Vec<u8> },
}

/// 只读预检：核对已有 v3 快照及独立清单，只保留同一次读取的 ETag。
///
/// @since Beta v0.14.2
async fn preflight_publish(
  webdav: &Webdav,
  expectation: Option<&PublishExpectation>,
) -> SyncResult<PreflightPublish> {
  if let Some(resource) = webdav.get_for_publish(CURRENT_FILE).await? {
    if matches!(expectation, Some(PublishExpectation::Empty | PublishExpectation::Resume { .. })) {
      return Err(DIRECTORY_CHANGED);
    }
    let metadata = parse_metadata(&resource.bytes, None)?;
    if let Some(PublishExpectation::Existing { snapshot_id, sha256 }) = expectation
      && (&metadata.snapshot_id != snapshot_id || &metadata.sha256 != sha256)
    {
      return Err(DIRECTORY_CHANGED);
    }
    let etag = resource.etag.ok_or(UNSUPPORTED)?;
    // 保持失败关闭：已有快照损坏时不覆盖其指针，也不尝试修复。
    let snapshot = verified_snapshot(webdav, &metadata).await?;
    let current_fingerprint = expectation
      .map(|_| validate_snapshot_fingerprint(&snapshot).map_err(|_| INTEGRITY))
      .transpose()?;
    verify_history_manifest(webdav, &metadata).await?;
    Ok(PreflightPublish {
      previous_etag: Some(etag),
      current_metadata: Some(metadata),
      current_fingerprint,
    })
  } else {
    if matches!(expectation, Some(PublishExpectation::Existing { .. })) {
      return Err(DIRECTORY_CHANGED);
    }
    if let Some(expected) = expectation {
      let listing = webdav.list_depth_one().await.map_err(directory_listing_error_static)?;
      if initial_expectation(webdav, &listing.entries).await?.as_ref() != Some(expected) {
        return Err(DIRECTORY_CHANGED);
      }
    } else {
      webdav.check_directory().await?;
    }
    Ok(PreflightPublish { previous_etag: None, current_metadata: None, current_fingerprint: None })
  }
}

/// 指纹命中后在原操作截止时间内重新确认 current，确认失败时不进入任何写入阶段。
/// @since Beta v0.14.2
async fn confirm_current_unchanged(
  webdav: &Webdav,
  preflight: &PreflightPublish,
  deadline: Instant,
) -> SyncResult<()> {
  let expected_etag = preflight.previous_etag.as_ref().ok_or(DIRECTORY_CHANGED)?;
  let expected_metadata = preflight.current_metadata.as_ref().ok_or(DIRECTORY_CHANGED)?;
  let resource = timeout_at(deadline, webdav.get_for_publish(CURRENT_FILE))
    .await
    .map_err(|_| TIMEOUT)??
    .ok_or(DIRECTORY_CHANGED)?;
  if resource.etag.as_ref() != Some(expected_etag) {
    return Err(DIRECTORY_CHANGED);
  }
  let metadata = parse_metadata(&resource.bytes, None).map_err(|_| DIRECTORY_CHANGED)?;
  if metadata != *expected_metadata {
    return Err(DIRECTORY_CHANGED);
  }
  Ok(())
}

/// 创建并读回不可变的数据和历史清单，不触碰 current；返回已校验的 ID 和指针内容。
/// @since Beta v0.14.2
async fn upload_history(
  webdav: &Webdav,
  snapshot: String,
  expectation: Option<&PublishExpectation>,
) -> SyncResult<(SnapshotMetadata, Vec<u8>)> {
  validate_payload_version(&snapshot)?;
  let sha256 = digest(snapshot.as_bytes());
  let (id, reuse_snapshot, reuse_manifest) = match expectation {
    Some(PublishExpectation::Resume { snapshot_id, sha256: expected, has_manifest }) => {
      if expected != &sha256 {
        return Err(
          "WEBDAV_RESUME_MISMATCH：本机记录与中断的快照不同，请保留原目录并改用空目录上传",
        );
      }
      (parse_snapshot_id(snapshot_id).ok_or(INVALID_METADATA)?, true, *has_manifest)
    }
    _ => (Uuid::new_v4(), false, false),
  };
  let append = matches!(expectation, Some(PublishExpectation::Append {}));
  if append {
    check_append_directory(webdav).await?;
  } else {
    probe_conditions(webdav).await?;
  }
  let metadata = SnapshotMetadata {
    format_version: MANIFEST_FORMAT_VERSION,
    snapshot_id: id.to_string(),
    snapshot_file: snapshot_filename(id),
    byte_length: snapshot.len() as u64,
    sha256,
  };
  let pointer = serde_json::to_vec(&metadata).map_err(|_| INVALID_METADATA)?;
  let manifest = manifest_filename(id);
  if append {
    // UUID 由本次操作生成。两个文件名都必须先确认不存在，不复用任何远端 ID。
    for name in [&metadata.snapshot_file, &manifest] {
      if webdav.get(name, MAX_METADATA_BYTES).await?.is_some() {
        return Err(OBJECT_EXISTS);
      }
    }
    webdav.put_unique(&metadata.snapshot_file, snapshot.into_bytes()).await?;
  } else if !reuse_snapshot {
    webdav.put_new(&metadata.snapshot_file, snapshot.into_bytes()).await?;
  }
  verified_snapshot(webdav, &metadata).await?;
  if reuse_manifest {
    verify_history_manifest(webdav, &metadata).await?;
    return Ok((metadata, pointer));
  }
  if append {
    webdav.put_unique(&manifest, pointer.clone()).await?;
  } else {
    webdav.put_new(&manifest, pointer.clone()).await?;
  }
  let stored_manifest = webdav.get(&manifest, MAX_METADATA_BYTES).await?.ok_or(INTEGRITY)?;
  if stored_manifest.bytes != pointer {
    return Err(INTEGRITY);
  }
  Ok((metadata, pointer))
}

/// 仅提交一次 current；除明确拒绝外，不能断言写入未发生。
/// @since Beta v0.14.2
async fn publish_current(
  webdav: &Webdav,
  pointer: Vec<u8>,
  previous_etag: Option<HeaderValue>,
) -> Result<(), CurrentIssue> {
  let condition = match &previous_etag {
    Some(etag) => (IF_MATCH, etag.clone()),
    None => (IF_NONE_MATCH, HeaderValue::from_static("*")),
  };
  match webdav.put(CURRENT_FILE, pointer.clone(), condition).await {
    Ok(StatusCode::PRECONDITION_FAILED) => return Err(CurrentIssue::Conflict),
    Ok(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => return Err(CurrentIssue::Auth),
    Ok(status) if put_succeeded(status) => (),
    _ => return Err(CurrentIssue::Unknown),
  }
  let published = webdav
    .get_for_publish(CURRENT_FILE)
    .await
    .map_err(|_| CurrentIssue::Unknown)?
    .ok_or(CurrentIssue::Unknown)?;
  if published.bytes != pointer || published.etag.is_none() || published.etag == previous_etag {
    return Err(CurrentIssue::Unknown);
  }
  Ok(())
}

/// 预检通过后才导出；历史校验后的任何 current 结果（含超时）均保留已验证的 ID。
///
/// @since Beta v0.14.2
#[cfg(test)]
pub(crate) async fn upload_snapshot(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  load_snapshot: impl Future<Output = Result<String, String>>,
) -> Result<PublishOutcome, String> {
  upload_snapshot_inner(address, username, password, use_proxy, unsafe_http, None, async {
    load_snapshot.await.map(|snapshot| PreparedSnapshot { snapshot, fingerprint: None })
  })
  .await
}

/// 生产发布入口要求传入已扫描的发布条件，只有更新已有快照时需要比较业务指纹。
/// @since Beta v0.14.2
pub(crate) async fn upload_snapshot_checked_prepared(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  expectation: PublishExpectation,
  load_snapshot: impl Future<Output = Result<PreparedSnapshot, String>>,
) -> Result<PublishOutcome, String> {
  upload_snapshot_inner(
    address,
    username,
    password,
    use_proxy,
    unsafe_http,
    Some(expectation),
    load_snapshot,
  )
  .await
}

/// UI 明确区分首次上传和更新；None 只供既有后端回归入口使用。
/// @since Beta v0.14.2
async fn upload_snapshot_inner(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  expectation: Option<PublishExpectation>,
  load_snapshot: impl Future<Output = Result<PreparedSnapshot, String>>,
) -> Result<PublishOutcome, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  let deadline = Instant::now() + OPERATION_TIMEOUT;
  let plan = timeout_at(deadline, async {
    // 已有 current 时必须在导出前取得原始 ETag。首次、恢复和追加先确认目标目录
    // 可访问，完整目录及标准文件检查留到导出后、首次写入前执行。
    let preflight = match expectation {
      None | Some(PublishExpectation::Existing { .. }) => {
        Some(preflight_publish(&webdav, expectation.as_ref()).await?)
      }
      Some(_) => {
        webdav.list_depth(false).await.map_err(|error| match error {
          DirectoryListingError::Invalid | DirectoryListingError::Unsupported => DIRECTORY_CHANGED,
          other => directory_listing_error_static(other),
        })?;
        None
      }
    };
    let PreparedSnapshot { snapshot, fingerprint: local_fingerprint } = load_snapshot.await?;
    if snapshot.len() > MAX_SNAPSHOT_BYTES {
      return Err(TOO_LARGE.to_owned());
    }
    if matches!(expectation, Some(PublishExpectation::Append {})) {
      let (metadata, _) = upload_history(&webdav, snapshot, expectation.as_ref()).await?;
      return Ok(PublishPlan::Complete(PublishOutcome {
        snapshot_id: metadata.snapshot_id,
        sha256: metadata.sha256,
        historical_verified: true,
        current_confirmed: false,
        current_issue: None,
        history_only: Some(true),
        unchanged: None,
      }));
    }
    let preflight = match preflight {
      Some(initial) => initial,
      None => preflight_publish(&webdav, expectation.as_ref()).await?,
    };
    if let (Some(local_fingerprint), Some(remote_fingerprint)) =
      (local_fingerprint.as_ref(), preflight.current_fingerprint.as_ref())
    {
      if local_fingerprint.matches(remote_fingerprint) {
        confirm_current_unchanged(&webdav, &preflight, deadline).await.map_err(str::to_string)?;
        let metadata = preflight.current_metadata.ok_or_else(|| DIRECTORY_CHANGED.to_owned())?;
        return Ok(PublishPlan::Complete(PublishOutcome {
          snapshot_id: metadata.snapshot_id,
          sha256: metadata.sha256,
          historical_verified: true,
          current_confirmed: true,
          current_issue: None,
          history_only: None,
          unchanged: Some(true),
        }));
      }
    }
    let (metadata, pointer) =
      upload_history(&webdav, snapshot, expectation.as_ref()).await.map_err(str::to_string)?;
    Ok(PublishPlan::Upload { previous_etag: preflight.previous_etag, metadata, pointer })
  })
  .await
  .map_err(|_| TIMEOUT.to_string())??;
  let (previous_etag, metadata, pointer) = match plan {
    PublishPlan::Complete(outcome) => return Ok(outcome),
    PublishPlan::Upload { previous_etag, metadata, pointer } => (previous_etag, metadata, pointer),
  };
  // 在 current 提交前保留历史 ID；两阶段共享原操作截止时间，不续期。
  let current_issue = if Instant::now() >= deadline {
    Some(CurrentIssue::Unknown)
  } else {
    timeout_at(deadline, publish_current(&webdav, pointer, previous_etag))
      .await
      .unwrap_or(Err(CurrentIssue::Unknown))
      .err()
  };
  Ok(PublishOutcome {
    snapshot_id: metadata.snapshot_id,
    sha256: metadata.sha256,
    historical_verified: true,
    current_confirmed: current_issue.is_none(),
    current_issue,
    history_only: None,
    unchanged: None,
  })
}
