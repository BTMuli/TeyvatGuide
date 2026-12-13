//! WebDAV 快照传输：写入并校验快照和独立清单，只有标准模式条件发布 current。
//!
//! 条件写入不保证任意 WebDAV 实现原子替换 current；已知历史 ID 可绕开损坏的 current。
//!
//! HTTP 必须由调用方显式允许；它会泄露凭证和数据，也无法抵御篡改。
//! 本模块不保存凭证、不删除远程对象，也不将 URL、凭证或响应体写入错误或日志。
//! @since Beta v0.14.2

use super::data::SnapshotSummaryCounts;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[cfg(test)]
use std::future::Future;

#[cfg(test)]
use reqwest::header::{ETAG, HeaderMap, HeaderValue};

#[cfg(test)]
use uuid::Uuid;

mod directory;
mod download;
mod initial;
mod listing;
mod publish;
mod snapshot;
mod transport;

const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 8 * 1024;
const MANIFEST_FORMAT_VERSION: u32 = 3;
const CURRENT_FILE: &str = "teyvatguide-sync-current.json";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const OPERATION_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_DIRECTORY_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_DIRECTORY_RESPONSES: usize = 2048;
const MAX_DIRECTORY_XML_DEPTH: usize = 16;
const DAV_NAMESPACE: &str = "DAV:";

const INVALID_URL: &str =
  "WEBDAV_INVALID_URL：请输入有效的 HTTP(S) WebDAV 地址和目录，不含账号、查询或片段";
const INSECURE_HTTP: &str = "WEBDAV_HTTP_INSECURE：明文 HTTP 会暴露账号、密码和数据，必须明确允许";
const INVALID_CREDENTIALS: &str = "WEBDAV_INVALID_CREDENTIALS：用户名或密码格式无效";
const TOO_LARGE: &str = "WEBDAV_TOO_LARGE：快照超过 16 MiB 上限，未上传";
const RESPONSE_TOO_LARGE: &str =
  "WEBDAV_RESPONSE_TOO_LARGE：远程响应超过安全上限；当前快照不可用时，可尝试用之前的快照 ID 恢复";
const CLIENT_ERROR: &str = "WEBDAV_CLIENT_ERROR：无法创建网络客户端";
const NETWORK: &str = "WEBDAV_NETWORK：连接失败或响应读取失败";
const TIMEOUT: &str = "WEBDAV_TIMEOUT：传输超时，请检查网络和服务状态";
const AUTH: &str = "WEBDAV_AUTH：认证失败或无访问权限";
const REDIRECT: &str = "WEBDAV_REDIRECT：服务器重定向不受支持";
const HTTP_ERROR: &str = "WEBDAV_HTTP_ERROR：服务器请求失败，请检查目录和服务状态";
const DIRECTORY_NOT_FOUND: &str =
  "WEBDAV_DIRECTORY_NOT_FOUND：远程目录不存在，请检查 WebDAV 地址和目录";
const NOT_FOUND: &str = "WEBDAV_NOT_FOUND：找不到当前快照；已有快照时，可尝试用之前的快照 ID 恢复";
const HISTORY_NOT_FOUND: &str = "WEBDAV_NOT_FOUND：找不到指定快照 ID 的历史清单";
const INVALID_SNAPSHOT_IDS: &str = "WEBDAV_INVALID_SNAPSHOT_IDS：历史快照 ID 数量无效";
const HISTORY_UNSAFE: &str =
  "WEBDAV_HISTORY_UNSAFE：当前快照的独立历史清单缺失、损坏或不匹配；请保留原目录，改用新目录发布";
const INVALID_SNAPSHOT_ID: &str = "WEBDAV_INVALID_SNAPSHOT_ID：历史快照 ID 格式无效";
const INVALID_METADATA: &str = "WEBDAV_INVALID_METADATA：远程快照元数据无效或版本不受支持；当前快照不可用时，可尝试用之前的快照 ID 恢复";
const VERSION_UNSUPPORTED: &str =
  "WEBDAV_VERSION_UNSUPPORTED：远程快照清单版本不受支持，请升级应用，或尝试用之前的快照 ID 恢复";
const INTEGRITY: &str =
  "WEBDAV_INTEGRITY：远程快照缺失或完整性校验失败；当前快照不可用时，可尝试用之前的快照 ID 恢复";
const UNSUPPORTED: &str = "WEBDAV_UNSUPPORTED：服务器未通过强 ETag 和条件写入检查。可在连接页开启兼容模式，选择独立空目录。";
const OBJECT_EXISTS: &str = "WEBDAV_CONFLICT：本次历史快照对象已存在，未尝试更新当前快照";
const DIRECTORY_UNSUPPORTED: &str =
  "WEBDAV_DIRECTORY_UNSUPPORTED：服务器未提供完整的只读 WebDAV 目录列表";
const DIRECTORY_CHANGED: &str =
  "WEBDAV_DIRECTORY_CHANGED：远程目录在确认后已变化，请重新扫描后再上传";
const CURRENT_INVALID_MESSAGE: &str = "当前快照无效，不能自动拉取或上传；可按历史 ID 尝试恢复。";
const CURRENT_READY: &str = "当前快照有效，可以拉取或上传。";

type SyncResult<T> = Result<T, &'static str>;

/// 三步向导的只读目录扫描结果；不包含快照内容、URL 或凭据。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryScan {
  pub(crate) kind: DirectoryScanKind,
  pub(crate) snapshot_id: Option<String>,
  /// 仅在当前快照内容校验通过后提供，不依赖上传权限或强 ETag。
  pub(crate) snapshot_sha256: Option<String>,
  /// 独立历史清单是否与已校验的当前快照一致。
  pub(crate) history_verified: bool,
  pub(crate) history_ids: Vec<String>,
  pub(crate) history_listed: bool,
  pub(crate) publish_expectation: Option<PublishExpectation>,
  pub(crate) can_pull: bool,
  pub(crate) message: String,
}

/// 发布绑定已检查的首次上传目录、中断对象或现有 current。
/// @since Beta v0.14.2
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
  tag = "kind",
  rename_all = "camelCase",
  rename_all_fields = "camelCase",
  deny_unknown_fields
)]
pub(crate) enum PublishExpectation {
  Empty,
  /// 明确选择兼容模式，仅追加使用新 ID 的历史快照。
  Append {},
  Resume {
    snapshot_id: String,
    sha256: String,
    has_manifest: bool,
  },
  Existing {
    snapshot_id: String,
    sha256: String,
  },
}

/// 目录扫描的固定状态，不让前端根据自由文本推断权限。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DirectoryScanKind {
  Empty,
  Retry,
  Ready,
  History,
  Foreign,
  Invalid,
  Unverified,
}

/// 仅在数据和独立清单均读回并校验后才返回；current 未确认也可按此 ID 恢复数据。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublishOutcome {
  pub(crate) snapshot_id: String,
  pub(crate) sha256: String,
  historical_verified: bool,
  pub(crate) current_confirmed: bool,
  current_issue: Option<CurrentIssue>,
  /// 兼容发布完成后不创建 current，也无需再核对最新指针。
  #[serde(skip_serializing_if = "Option::is_none")]
  pub(crate) history_only: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub(crate) unchanged: Option<bool>,
}

/// 核对只返回比较结果，不返回记录、路径或凭据。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublishCheck {
  current_confirmed: bool,
}

/// 实际读回并校验过的快照身份；不含记录、路径或凭据。
/// @since Beta v0.14.2
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SnapshotSource {
  pub(crate) snapshot_id: String,
  pub(crate) sha256: String,
}

impl SnapshotSource {
  /// 核对用户确认的历史来源，不以之后的最新指针替换它。
  /// @since Beta v0.14.2
  pub(crate) fn matches(&self, snapshot_id: &str, sha256: &str) -> bool {
    self.snapshot_id == snapshot_id && self.sha256 == sha256
  }
}

/// 仅在后端使用的已验证内容与来源，原始记录不返回 WebView。
/// @since Beta v0.14.2
pub(crate) struct DownloadedSnapshot {
  pub(crate) snapshot: String,
  pub(crate) source: SnapshotSource,
}

/// 只读历史快照概要；失败项不返回推测的时间、字节数或记录数量。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SnapshotSummary {
  pub(crate) snapshot_id: String,
  pub(crate) modified_at: Option<String>,
  pub(crate) byte_length: Option<u64>,
  pub(crate) counts: Option<SnapshotSummaryCounts>,
  pub(crate) error: Option<String>,
}

/// current 未确认的原因；不能据此自动重试或回滚。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
enum CurrentIssue {
  /// 412：服务器明确拒绝本次条件写入；不说明当前究竟是哪份快照。
  Conflict,
  /// 服务器明确拒绝 current PUT 的认证或权限。
  Auth,
  /// 写入或读回未能确认；可能已写入、部分写入或未写入。
  Unknown,
}

/// current 和独立历史清单共用的固定 v3 信封。
///
/// @since Beta v0.14.2
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SnapshotMetadata {
  format_version: u32,
  snapshot_id: String,
  snapshot_file: String,
  byte_length: u64,
  sha256: String,
}

pub(crate) use directory::{list_directories, scan_directory, test_connection};
pub(crate) use download::{check_publish, download_snapshot_with_source, snapshot_summaries};
pub(crate) use publish::upload_snapshot_checked_prepared;
pub(crate) use transport::{parse_directory, validate_password, validate_username};

#[cfg(test)]
pub(crate) use publish::upload_snapshot;

#[cfg(test)]
use snapshot::{digest, manifest_filename, parse_metadata, parse_snapshot_id, snapshot_filename};
#[cfg(test)]
use transport::strong_etag;

#[cfg(test)]
#[path = "../../tests/record_sync/webdav.rs"]
mod tests;

#[cfg(test)]
pub(crate) use tests::download_snapshot;
