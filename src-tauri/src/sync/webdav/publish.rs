//! WebDAV 两阶段历史写入、条件发布和上传入口。
//! @since Beta v0.14.2

use super::super::data::{BusinessFingerprint, PreparedSnapshot, validate_snapshot_fingerprint};
use super::directory::directory_listing_error_static;
use super::snapshot::{
  digest, manifest_filename, parse_metadata, snapshot_filename, validate_payload_version,
  verified_snapshot, verify_history_manifest,
};
use super::transport::{Webdav, create_webdav, probe_put_error, put_succeeded};
use super::{
  CURRENT_FILE, CurrentIssue, DIRECTORY_CHANGED, INTEGRITY, INVALID_METADATA,
  MANIFEST_FORMAT_VERSION, MAX_METADATA_BYTES, MAX_SNAPSHOT_BYTES, OPERATION_TIMEOUT,
  PublishExpectation, PublishOutcome, SnapshotMetadata, SyncResult, TIMEOUT, TOO_LARGE,
  UNSUPPORTED,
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

/// 生产导出同时携带业务指纹；旧测试入口仍只提供原始快照字符串。
/// @since Beta v0.14.2
enum SnapshotPayload {
  #[cfg(test)]
  Plain(String),
  Prepared(PreparedSnapshot),
}

/// 在 current 指针提交前区分已确认不变和需要执行普通发布的结果。
/// @since Beta v0.14.2
enum PublishPlan {
  Unchanged(PublishOutcome),
  Upload { previous_etag: Option<HeaderValue>, metadata: SnapshotMetadata, pointer: Vec<u8> },
}

/// 用唯一小探针核验条件创建、条件更新和强 ETag；探针不含用户数据且不会删除。
///
/// 探测只能发现本次请求中可观察到的协议错误，不能证明恶意服务器或不同资源上的行为。
///
/// @since Beta v0.14.2
async fn probe_conditions(webdav: &Webdav) -> SyncResult<()> {
  let id = Uuid::new_v4();
  let filename = format!("teyvatguide-sync-probe-{id}.json");
  let original = br#"{"probe":1}"#.to_vec();
  let replacement = br#"{"probe":2}"#.to_vec();
  let any = HeaderValue::from_static("*");
  let status = webdav.put(&filename, original.clone(), (IF_NONE_MATCH, any.clone())).await?;
  if !put_succeeded(status) {
    return Err(probe_put_error(status));
  }
  let first = webdav.get(&filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  let first_etag = first.etag.ok_or(UNSUPPORTED)?;
  if first.bytes != original {
    return Err(UNSUPPORTED);
  }

  let status = webdav.put(&filename, replacement.clone(), (IF_NONE_MATCH, any)).await?;
  if status != StatusCode::PRECONDITION_FAILED {
    return Err(probe_put_error(status));
  }
  let after_none = webdav.get(&filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  if after_none.bytes != original || after_none.etag.as_ref() != Some(&first_etag) {
    return Err(UNSUPPORTED);
  }

  let stale =
    HeaderValue::from_str(&format!("\"teyvatguide-invalid-{id}\"")).map_err(|_| UNSUPPORTED)?;
  if stale == first_etag {
    return Err(UNSUPPORTED);
  }
  let status = webdav.put(&filename, replacement.clone(), (IF_MATCH, stale)).await?;
  if status != StatusCode::PRECONDITION_FAILED {
    return Err(probe_put_error(status));
  }
  let after_stale = webdav.get(&filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  if after_stale.bytes != original || after_stale.etag.as_ref() != Some(&first_etag) {
    return Err(UNSUPPORTED);
  }

  let status = webdav.put(&filename, replacement.clone(), (IF_MATCH, first_etag.clone())).await?;
  if !put_succeeded(status) {
    return Err(probe_put_error(status));
  }
  let changed = webdav.get(&filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  if changed.bytes != replacement || changed.etag.is_none() || changed.etag == Some(first_etag) {
    return Err(UNSUPPORTED);
  }
  Ok(())
}

/// 只读预检：核对已有 v3 快照及独立清单，只保留同一次读取的 ETag。
///
/// @since Beta v0.14.2
async fn preflight_publish(
  webdav: &Webdav,
  expectation: Option<&PublishExpectation>,
) -> SyncResult<PreflightPublish> {
  if let Some(resource) = webdav.get(CURRENT_FILE, MAX_METADATA_BYTES).await? {
    if matches!(expectation, Some(PublishExpectation::Empty)) {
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
    if matches!(expectation, Some(PublishExpectation::Empty)) {
      let listing = webdav.list_depth_one().await.map_err(directory_listing_error_static)?;
      if !listing.entries.is_empty() {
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
  let resource = timeout_at(deadline, webdav.get(CURRENT_FILE, MAX_METADATA_BYTES))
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
) -> SyncResult<(SnapshotMetadata, Vec<u8>)> {
  validate_payload_version(&snapshot)?;
  probe_conditions(webdav).await?;

  let id = Uuid::new_v4();
  let metadata = SnapshotMetadata {
    format_version: MANIFEST_FORMAT_VERSION,
    snapshot_id: id.to_string(),
    snapshot_file: snapshot_filename(id),
    byte_length: snapshot.len() as u64,
    sha256: digest(snapshot.as_bytes()),
  };
  let pointer = serde_json::to_vec(&metadata).map_err(|_| INVALID_METADATA)?;
  let manifest = manifest_filename(id);
  webdav.put_new(&metadata.snapshot_file, snapshot.into_bytes()).await?;
  verified_snapshot(webdav, &metadata).await?;
  webdav.put_new(&manifest, pointer.clone()).await?;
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
    .get(CURRENT_FILE, MAX_METADATA_BYTES)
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
  upload_snapshot_inner_with_payload(
    address,
    username,
    password,
    use_proxy,
    unsafe_http,
    None,
    async { load_snapshot.await.map(SnapshotPayload::Plain) },
  )
  .await
}

/// 生产发布入口同时保留本机业务指纹，用于确认 current 未变化时跳过上传。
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
  upload_snapshot_inner_with_payload(
    address,
    username,
    password,
    use_proxy,
    unsafe_http,
    Some(expectation),
    async { load_snapshot.await.map(SnapshotPayload::Prepared) },
  )
  .await
}

/// UI 明确区分首次上传和更新；None 只供既有后端回归入口使用。
/// @since Beta v0.14.2
async fn upload_snapshot_inner_with_payload(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  expectation: Option<PublishExpectation>,
  load_snapshot: impl Future<Output = Result<SnapshotPayload, String>>,
) -> Result<PublishOutcome, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  let deadline = Instant::now() + OPERATION_TIMEOUT;
  let plan = timeout_at(deadline, async {
    let preflight =
      preflight_publish(&webdav, expectation.as_ref()).await.map_err(str::to_string)?;
    let payload = load_snapshot.await?;
    let (snapshot, local_fingerprint) = match payload {
      #[cfg(test)]
      SnapshotPayload::Plain(snapshot) => (snapshot, None),
      SnapshotPayload::Prepared(prepared) => (prepared.snapshot, Some(prepared.fingerprint)),
    };
    if snapshot.len() > MAX_SNAPSHOT_BYTES {
      return Err(TOO_LARGE.to_string());
    }
    if matches!(expectation, Some(PublishExpectation::Empty)) {
      preflight_publish(&webdav, expectation.as_ref()).await.map_err(str::to_string)?;
    }
    if let (Some(local_fingerprint), Some(remote_fingerprint)) =
      (local_fingerprint.as_ref(), preflight.current_fingerprint.as_ref())
    {
      if local_fingerprint.matches(remote_fingerprint) {
        confirm_current_unchanged(&webdav, &preflight, deadline).await.map_err(str::to_string)?;
        let metadata = preflight.current_metadata.ok_or_else(|| DIRECTORY_CHANGED.to_owned())?;
        return Ok(PublishPlan::Unchanged(PublishOutcome {
          snapshot_id: metadata.snapshot_id,
          sha256: metadata.sha256,
          historical_verified: true,
          current_confirmed: true,
          current_issue: None,
          unchanged: Some(true),
        }));
      }
    }
    let (metadata, pointer) = upload_history(&webdav, snapshot).await.map_err(str::to_string)?;
    Ok(PublishPlan::Upload { previous_etag: preflight.previous_etag, metadata, pointer })
  })
  .await
  .map_err(|_| TIMEOUT.to_string())??;
  let (previous_etag, metadata, pointer) = match plan {
    PublishPlan::Unchanged(outcome) => return Ok(outcome),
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
    unchanged: None,
  })
}
