//! WebDAV 下载、发布核对和历史快照概要。
//! @since Beta v0.14.2

use super::super::data::{validate_snapshot_counts, validate_snapshot_for_directory};
use super::snapshot::{
  manifest_filename, parse_metadata, parse_snapshot_id, verified_snapshot, verify_history_manifest,
};
use super::transport::{Webdav, create_webdav};
use super::{
  AUTH, CURRENT_FILE, DownloadedSnapshot, HISTORY_NOT_FOUND, INTEGRITY, INVALID_SNAPSHOT_ID,
  INVALID_SNAPSHOT_IDS, MAX_METADATA_BYTES, NETWORK, NOT_FOUND, OPERATION_TIMEOUT, PublishCheck,
  REDIRECT, SnapshotMetadata, SnapshotSource, SnapshotSummary, SyncResult, TIMEOUT,
};
use tokio::time::timeout;
use uuid::Uuid;

/// 读取有效的 current 元数据；有指定 ID 时不把其他快照当作匹配。
/// @since Beta v0.14.2
async fn read_current_metadata(
  webdav: &Webdav,
  id: Option<Uuid>,
) -> SyncResult<Option<SnapshotMetadata>> {
  let Some(resource) = webdav.get(CURRENT_FILE, MAX_METADATA_BYTES).await? else {
    return Ok(None);
  };
  let metadata = parse_metadata(&resource.bytes, None)?;
  Ok(id.is_none_or(|id| metadata.snapshot_id == id.to_string()).then_some(metadata))
}

/// 按指定 ID 优先读取独立清单；仅清单 404 时检查匹配的 current，并保留缺失语义。
/// @since Beta v0.14.2
async fn read_snapshot_metadata(
  webdav: &Webdav,
  id: Option<Uuid>,
  history_only: bool,
) -> SyncResult<(SnapshotMetadata, Option<String>)> {
  match id {
    Some(id) => match webdav.get(&manifest_filename(id), MAX_METADATA_BYTES).await? {
      Some(resource) => Ok((parse_metadata(&resource.bytes, Some(id))?, resource.last_modified)),
      None if history_only => Err(HISTORY_NOT_FOUND),
      None => Ok((read_current_metadata(webdav, Some(id)).await?.ok_or(HISTORY_NOT_FOUND)?, None)),
    },
    None if history_only => Err(INVALID_SNAPSHOT_ID),
    None => Ok((read_current_metadata(webdav, None).await?.ok_or(NOT_FOUND)?, None)),
  }
}

/// 读取并完整校验指定模式下的快照内容。
///
/// @since Beta v0.14.2
async fn download_inner(
  webdav: Webdav,
  id: Option<Uuid>,
  history_only: bool,
) -> SyncResult<DownloadedSnapshot> {
  let (metadata, _) = read_snapshot_metadata(&webdav, id, history_only).await?;
  let snapshot = verified_snapshot(&webdav, &metadata).await?;
  Ok(DownloadedSnapshot {
    snapshot,
    source: SnapshotSource { snapshot_id: metadata.snapshot_id, sha256: metadata.sha256 },
  })
}

/// 返回同一次已验证读取的实际 ID 和内容摘要，供后续明确采用时绑定来源。
/// @since Beta v0.14.2
pub(crate) async fn download_snapshot_with_source(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  snapshot_id: Option<String>,
  history_only: bool,
) -> Result<DownloadedSnapshot, String> {
  let id = match snapshot_id {
    Some(id) => Some(parse_snapshot_id(&id).ok_or(INVALID_SNAPSHOT_ID)?),
    None => None,
  };
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  timeout(OPERATION_TIMEOUT, download_inner(webdav, id, history_only))
    .await
    .map_err(|_| TIMEOUT.to_string())?
    .map_err(str::to_string)
}

/// 列表只读清单。用户请求统计时才读取快照并校验摘要和四表结构。
/// @since Beta v0.14.2
async fn snapshot_summary_inner(
  webdav: &Webdav,
  snapshot_id: &str,
  id: Uuid,
  include_counts: bool,
  history_only: bool,
) -> Result<SnapshotSummary, String> {
  let (metadata, modified_at) =
    read_snapshot_metadata(webdav, Some(id), history_only).await.map_err(str::to_owned)?;
  let counts = if include_counts {
    let snapshot = verified_snapshot(webdav, &metadata).await?;
    Some(validate_snapshot_counts(&snapshot)?)
  } else {
    None
  };
  Ok(SnapshotSummary {
    snapshot_id: snapshot_id.to_owned(),
    modified_at,
    byte_length: Some(metadata.byte_length),
    counts,
    error: None,
  })
}

/// 失败项只返回固定安全错误，并清空所有无法验证的概要字段。
/// @since Beta v0.14.2
fn failed_snapshot_summary(snapshot_id: &str, error: String) -> SnapshotSummary {
  SnapshotSummary {
    snapshot_id: snapshot_id.to_owned(),
    modified_at: None,
    byte_length: None,
    counts: None,
    error: Some(error),
  }
}

/// 鉴权、连接和重定向错误影响整个请求，不伪造成逐项摘要失败。
/// @since Beta v0.14.2
fn is_snapshot_summary_fatal_error(error: &str) -> bool {
  matches!(error, AUTH | NETWORK | TIMEOUT | REDIRECT)
}

/// 逐个读取最多四个历史快照；单个清单或数据对象失败不影响其他 ID。
/// @since Beta v0.14.2
async fn snapshot_summaries_inner(
  webdav: &Webdav,
  snapshot_ids: &[(String, Uuid)],
  include_counts: bool,
  history_only: bool,
) -> Result<Vec<SnapshotSummary>, String> {
  let mut summaries = Vec::with_capacity(snapshot_ids.len());
  for (snapshot_id, id) in snapshot_ids {
    let summary =
      match snapshot_summary_inner(webdav, snapshot_id, *id, include_counts, history_only).await {
        Ok(summary) => summary,
        Err(error) if is_snapshot_summary_fatal_error(&error) => return Err(error),
        Err(error) => failed_snapshot_summary(snapshot_id, error),
      };
    summaries.push(summary);
  }
  Ok(summaries)
}

/// 只读查询最多四份清单，完整统计每次限一份快照。
/// @since Beta v0.14.2
pub(crate) async fn snapshot_summaries(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  snapshot_ids: Vec<String>,
  include_counts: bool,
  history_only: bool,
) -> Result<Vec<SnapshotSummary>, String> {
  if snapshot_ids.is_empty()
    || snapshot_ids.len() > 4
    || (include_counts && snapshot_ids.len() != 1)
  {
    return Err(INVALID_SNAPSHOT_IDS.to_owned());
  }
  let parsed_ids = snapshot_ids
    .into_iter()
    .map(|snapshot_id| {
      let id = parse_snapshot_id(&snapshot_id).ok_or(INVALID_SNAPSHOT_ID)?;
      Ok((snapshot_id, id))
    })
    .collect::<Result<Vec<_>, &'static str>>()
    .map_err(str::to_owned)?;
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_owned)?;
  timeout(
    OPERATION_TIMEOUT,
    snapshot_summaries_inner(&webdav, &parsed_ids, include_counts, history_only),
  )
  .await
  .map_err(|_| TIMEOUT.to_owned())?
}

/// 只读核对指定 ID：匹配 current、独立清单和数据时才确认，不写入或导入。
/// @since Beta v0.14.2
pub(crate) async fn check_publish(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  snapshot_id: String,
  sha256: String,
) -> Result<PublishCheck, String> {
  let id = parse_snapshot_id(&snapshot_id).ok_or(INVALID_SNAPSHOT_ID)?;
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  timeout(OPERATION_TIMEOUT, async {
    let Some(current) = read_current_metadata(&webdav, Some(id)).await? else {
      return Ok(PublishCheck { current_confirmed: false });
    };
    verify_history_manifest(&webdav, &current).await?;
    if current.sha256 != sha256 {
      return Err(INTEGRITY);
    }
    let snapshot = verified_snapshot(&webdav, &current).await?;
    if !validate_snapshot_for_directory(&snapshot) {
      return Err(INTEGRITY);
    }
    Ok(PublishCheck { current_confirmed: true })
  })
  .await
  .map_err(|_| TIMEOUT.to_string())?
  .map_err(str::to_string)
}
