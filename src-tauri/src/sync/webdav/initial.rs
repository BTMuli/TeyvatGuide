//! WebDAV 首次上传的目录判定、中断恢复和条件写入探测。
//! @since Beta v0.14.2

use super::super::data::validate_snapshot_for_directory;
use super::listing::DirectoryEntry;
use super::snapshot::{digest, parse_snapshot_id, verify_history_manifest};
use super::transport::{Resource, Webdav, probe_put_error, put_succeeded};
use super::{
  HISTORY_UNSAFE, MANIFEST_FORMAT_VERSION, MAX_METADATA_BYTES, MAX_SNAPSHOT_BYTES,
  PublishExpectation, RESPONSE_TOO_LARGE, SnapshotMetadata, SyncResult, UNSUPPORTED,
};
use reqwest::{
  StatusCode,
  header::{HeaderValue, IF_MATCH, IF_NONE_MATCH},
};
use uuid::Uuid;

pub(super) const PROBE_FILE: &str = "teyvatguide-sync-probe-v3.json";
const FIRST: &[u8] = br#"{"probe":1}"#;
const SECOND: &[u8] = br#"{"probe":2}"#;
const MAX_PROBES: usize = 4;

/// 只接受已知内容和强 ETag，不改写同名的其他文件。
/// @since Beta v0.14.2
fn valid_probe(resource: &Resource) -> bool {
  resource.etag.is_some() && matches!(resource.bytes.as_slice(), FIRST | SECOND)
}

/// 空目录或只含受控探针时允许首次发布。中断恢复只接受一组同 ID 的数据和可选清单。
/// @since Beta v0.14.2
pub(super) async fn initial_expectation(
  webdav: &Webdav,
  entries: &[DirectoryEntry],
) -> SyncResult<Option<PublishExpectation>> {
  if entries.is_empty() {
    return Ok(Some(PublishExpectation::Empty));
  }
  if entries.len() > MAX_PROBES + 2 {
    return Ok(None);
  }
  let mut probes = Vec::new();
  let mut snapshot = None;
  let mut manifest = None;
  for entry in entries {
    if entry.collection || !entry.selectable {
      return Ok(None);
    }
    let Some(name) =
      entry.name.strip_prefix("teyvatguide-sync-").and_then(|name| name.strip_suffix(".json"))
    else {
      return Ok(None);
    };
    if entry.name == PROBE_FILE || name.strip_prefix("probe-").and_then(parse_snapshot_id).is_some()
    {
      probes.push(&entry.name);
    } else if let Some(id) = name.strip_suffix(".manifest").and_then(parse_snapshot_id) {
      if manifest.replace(id).is_some() {
        return Ok(None);
      }
    } else if let Some(id) = parse_snapshot_id(name) {
      if snapshot.replace(id).is_some() {
        return Ok(None);
      }
    } else {
      return Ok(None);
    }
  }
  if probes.is_empty() || probes.len() > MAX_PROBES || (manifest.is_some() && manifest != snapshot)
  {
    return Ok(None);
  }
  for probe in probes {
    match webdav.get(probe, MAX_METADATA_BYTES).await {
      Ok(Some(resource)) if valid_probe(&resource) => {}
      Err(error) if error != RESPONSE_TOO_LARGE => return Err(error),
      _ => return Ok(None),
    }
  }
  let Some(id) = snapshot else {
    return Ok(Some(PublishExpectation::Empty));
  };
  let file = super::snapshot::snapshot_filename(id);
  let resource = match webdav.get(&file, MAX_SNAPSHOT_BYTES).await {
    Ok(Some(resource)) => resource,
    Ok(None) | Err(RESPONSE_TOO_LARGE) => return Ok(None),
    Err(error) => return Err(error),
  };
  if !std::str::from_utf8(&resource.bytes).is_ok_and(validate_snapshot_for_directory) {
    return Ok(None);
  }
  let metadata = SnapshotMetadata {
    format_version: MANIFEST_FORMAT_VERSION,
    snapshot_id: id.to_string(),
    snapshot_file: file,
    byte_length: resource.bytes.len() as u64,
    sha256: digest(&resource.bytes),
  };
  if manifest.is_some() {
    match verify_history_manifest(webdav, &metadata).await {
      Ok(()) => {}
      Err(HISTORY_UNSAFE) => return Ok(None),
      Err(error) => return Err(error),
    }
  }
  Ok(Some(PublishExpectation::Resume {
    snapshot_id: metadata.snapshot_id,
    sha256: metadata.sha256,
    has_manifest: manifest.is_some(),
  }))
}

/// 交替写入两个固定值，重复核验条件创建、错误和正确的 If-Match。
/// @since Beta v0.14.2
pub(super) async fn probe_conditions(webdav: &Webdav) -> SyncResult<()> {
  let filename = PROBE_FILE;
  let any = HeaderValue::from_static("*");
  let first = match webdav.get(filename, MAX_METADATA_BYTES).await? {
    Some(resource) => resource,
    None => {
      let status = webdav.put(filename, FIRST.to_vec(), (IF_NONE_MATCH, any.clone())).await?;
      if !put_succeeded(status) {
        return Err(probe_put_error(status));
      }
      let created = webdav.get(filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
      if created.bytes != FIRST {
        return Err(UNSUPPORTED);
      }
      created
    }
  };
  if !valid_probe(&first) {
    return Err(UNSUPPORTED);
  }
  let first_etag = first.etag.ok_or(UNSUPPORTED)?;
  let original = first.bytes;
  let replacement = if original == FIRST { SECOND } else { FIRST };

  let status = webdav.put(filename, replacement.to_vec(), (IF_NONE_MATCH, any)).await?;
  if status != StatusCode::PRECONDITION_FAILED {
    return Err(probe_put_error(status));
  }
  let after_none = webdav.get(filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  if after_none.bytes != original || after_none.etag.as_ref() != Some(&first_etag) {
    return Err(UNSUPPORTED);
  }

  let stale = HeaderValue::from_str(&format!("\"teyvatguide-invalid-{}\"", Uuid::new_v4()))
    .map_err(|_| UNSUPPORTED)?;
  if stale == first_etag {
    return Err(UNSUPPORTED);
  }
  let status = webdav.put(filename, replacement.to_vec(), (IF_MATCH, stale)).await?;
  if status != StatusCode::PRECONDITION_FAILED {
    return Err(probe_put_error(status));
  }
  let after_stale = webdav.get(filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  if after_stale.bytes != original || after_stale.etag.as_ref() != Some(&first_etag) {
    return Err(UNSUPPORTED);
  }

  let status = webdav.put(filename, replacement.to_vec(), (IF_MATCH, first_etag.clone())).await?;
  if !put_succeeded(status) {
    return Err(probe_put_error(status));
  }
  let changed = webdav.get(filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
  if changed.bytes != replacement || changed.etag.is_none() || changed.etag == Some(first_etag) {
    return Err(UNSUPPORTED);
  }
  Ok(())
}
