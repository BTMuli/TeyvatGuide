//! WebDAV 快照清单、标识和完整性校验。
//! @since Beta v0.14.2

use super::super::data::SNAPSHOT_VERSION;
use super::transport::{Resource, Webdav};
use super::{
  HISTORY_UNSAFE, INTEGRITY, INVALID_METADATA, MANIFEST_FORMAT_VERSION, MAX_METADATA_BYTES,
  MAX_SNAPSHOT_BYTES, RESPONSE_TOO_LARGE, SnapshotMetadata, SyncResult, VERSION_UNSUPPORTED,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::str;
use uuid::Uuid;

/// 只识别固定的 v3 清单版本字段，不要求未来版本沿用现有字段。
///
/// @since Beta v0.14.2
#[derive(Deserialize)]
struct ManifestVersion {
  format_version: u64,
}

/// 用于校验清单与快照的版本配对；无需在网络层解码记录。
///
/// @since Beta v0.14.2
#[derive(Deserialize)]
struct PayloadVersion {
  version: u64,
}

/// 计算小写 SHA-256 摘要。
///
/// @since Beta v0.14.2
pub(super) fn digest(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

/// 只允许标准小写 UUIDv4 标识作为输入，不接受路径、编码别名或其他 UUID 版本。
///
/// @since Beta v0.14.2
pub(super) fn parse_snapshot_id(id: &str) -> Option<Uuid> {
  if id.len() != 36 {
    return None;
  }
  let uuid = Uuid::parse_str(id).ok()?;
  (uuid.get_version_num() == 4
    && uuid.get_variant() == uuid::Variant::RFC4122
    && uuid.to_string() == id)
    .then_some(uuid)
}

/// 由已生成或验证的 UUID 构造数据文件名。
///
/// @since Beta v0.14.2
pub(super) fn snapshot_filename(id: Uuid) -> String {
  format!("teyvatguide-sync-{id}.json")
}

/// 由已生成或验证的 UUID 构造与数据同 ID 的独立历史清单名。
///
/// @since Beta v0.14.2
pub(super) fn manifest_filename(id: Uuid) -> String {
  format!("teyvatguide-sync-{id}.manifest.json")
}

/// 先识别清单版本，再严格校验 ID、受控文件名、字节长度与摘要。
/// 历史清单还必须绑定请求的 ID。
///
/// @since Beta v0.14.2
pub(super) fn parse_metadata(
  bytes: &[u8],
  expected_id: Option<Uuid>,
) -> SyncResult<SnapshotMetadata> {
  let manifest = str::from_utf8(bytes).map_err(|_| INVALID_METADATA)?;
  // 清单必须是 JSON 对象；Serde 默认也允许用数组表示结构体。
  if !manifest.trim_start().starts_with('{') {
    return Err(INVALID_METADATA);
  }
  let version: ManifestVersion = serde_json::from_str(manifest).map_err(|_| INVALID_METADATA)?;
  match version.format_version {
    0 => return Err(INVALID_METADATA),
    value if value == MANIFEST_FORMAT_VERSION as u64 => {}
    _ => return Err(VERSION_UNSUPPORTED),
  }
  let metadata: SnapshotMetadata = serde_json::from_str(manifest).map_err(|_| INVALID_METADATA)?;
  let id = parse_snapshot_id(&metadata.snapshot_id).ok_or(INVALID_METADATA)?;
  if expected_id.is_some_and(|expected| expected != id)
    || metadata.snapshot_file != snapshot_filename(id)
    || metadata.byte_length > MAX_SNAPSHOT_BYTES as u64
    || metadata.sha256.len() != 64
    || !metadata.sha256.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
  {
    return Err(INVALID_METADATA);
  }
  Ok(metadata)
}

/// 校验快照必须使用固定的 v3 记录版本，不访问业务字段。
///
/// @since Beta v0.14.2
pub(super) fn validate_payload_version(snapshot: &str) -> SyncResult<u64> {
  if !snapshot.trim_start().starts_with('{') {
    return Err(INTEGRITY);
  }
  let version: PayloadVersion = serde_json::from_str(snapshot).map_err(|_| INTEGRITY)?;
  match version.version {
    value if value == SNAPSHOT_VERSION => Ok(value),
    0 => Err(INTEGRITY),
    _ => Err(VERSION_UNSUPPORTED),
  }
}

/// 从受限文件名读取快照，核对字节数、摘要以及清单与内容的配对版本。
///
/// @since Beta v0.14.2
pub(super) async fn verified_snapshot_resource(
  webdav: &Webdav,
  metadata: &SnapshotMetadata,
) -> SyncResult<Resource> {
  let resource = webdav.get(&metadata.snapshot_file, MAX_SNAPSHOT_BYTES).await?.ok_or(INTEGRITY)?;
  if resource.bytes.len() as u64 != metadata.byte_length
    || digest(&resource.bytes) != metadata.sha256
  {
    return Err(INTEGRITY);
  }
  let snapshot = str::from_utf8(&resource.bytes).map_err(|_| INTEGRITY)?;
  if validate_payload_version(snapshot)? != u64::from(metadata.format_version) {
    return Err(INTEGRITY);
  }
  Ok(resource)
}

/// 从已校验的资源返回快照文本；历史调用方不需要响应头元数据。
/// @since Beta v0.14.2
pub(super) async fn verified_snapshot(
  webdav: &Webdav,
  metadata: &SnapshotMetadata,
) -> SyncResult<String> {
  let resource = verified_snapshot_resource(webdav, metadata).await?;
  String::from_utf8(resource.bytes).map_err(|_| INTEGRITY)
}

/// 保证 current 被替换后，同一份已校验数据仍可从独立清单找到。
/// @since Beta v0.14.2
pub(super) async fn verify_history_manifest(
  webdav: &Webdav,
  current: &SnapshotMetadata,
) -> SyncResult<()> {
  // ID 已由 current 解析校验，此处只转换成构造文件名所需的类型。
  let id = Uuid::parse_str(&current.snapshot_id).map_err(|_| INVALID_METADATA)?;
  let resource = match webdav.get(&manifest_filename(id), MAX_METADATA_BYTES).await {
    Ok(Some(resource)) => resource,
    Ok(None) | Err(RESPONSE_TOO_LARGE) => return Err(HISTORY_UNSAFE),
    Err(error) => return Err(error),
  };
  let history = parse_metadata(&resource.bytes, Some(id)).map_err(|_| HISTORY_UNSAFE)?;
  if &history != current {
    return Err(HISTORY_UNSAFE);
  }
  Ok(())
}
