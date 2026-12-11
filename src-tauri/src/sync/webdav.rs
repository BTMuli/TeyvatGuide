//! WebDAV 快照传输：先写入并读回不可变的快照和独立清单，再条件发布 current。
//!
//! 条件写入不保证任意 WebDAV 实现原子替换 current；已知历史 ID 可绕开损坏的 current。
//!
//! HTTP 必须由调用方显式允许；它会泄露凭证和数据，也无法抵御篡改。
//! 本模块不保存凭证、不删除远程对象，也不将 URL、凭证或响应体写入错误或日志。
//! @since Beta v0.14.2

use super::data::{
  BusinessFingerprint, PreparedSnapshot, SNAPSHOT_VERSION, SnapshotSummaryCounts,
  validate_snapshot_counts, validate_snapshot_fingerprint, validate_snapshot_for_directory,
};
use chrono::{DateTime, SecondsFormat, Utc};
use percent_encoding::percent_decode_str;
use quick_xml::{
  XmlVersion,
  escape::unescape as unescape_xml,
  events::{BytesStart, Event},
  name::{QName, ResolveResult},
  reader::NsReader,
};
use reqwest::{
  Client, Method, Response, StatusCode,
  header::{
    ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_TYPE, ETAG, HeaderMap, HeaderName, HeaderValue,
    IF_MATCH, IF_NONE_MATCH, LAST_MODIFIED,
  },
  redirect::Policy,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
  collections::{BTreeMap, HashSet},
  future::Future,
  io::{BufRead, Cursor},
  str,
  time::Duration,
};
use tokio::time::{Instant, timeout, timeout_at};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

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
const UNSUPPORTED: &str = "WEBDAV_UNSUPPORTED：服务器未正确支持强 ETag 和条件写入";
const OBJECT_EXISTS: &str = "WEBDAV_CONFLICT：本次历史快照对象已存在，未尝试更新当前快照";
const DIRECTORY_UNSUPPORTED: &str =
  "WEBDAV_DIRECTORY_UNSUPPORTED：服务器未提供完整的只读 WebDAV 目录列表";
const DIRECTORY_CHANGED: &str =
  "WEBDAV_DIRECTORY_CHANGED：远程目录在确认后已变化，请重新扫描后再上传";
const CURRENT_INVALID_MESSAGE: &str = "当前快照无效，不能自动拉取或上传；可按历史 ID 尝试恢复。";
const CURRENT_READY: &str = "当前快照有效，可以拉取或上传。";

type SyncResult<T> = Result<T, &'static str>;

/// 只读目录列表；entries 包含所有可分类的直接子项，directories 仅含集合目录。
/// @since Beta v0.14.2
struct DirectoryListing {
  entries: Vec<DirectoryEntry>,
  directories: Vec<String>,
}

/// 一个已验证路径边界内的直接子项。
/// @since Beta v0.14.2
struct DirectoryEntry {
  name: String,
  collection: bool,
  selectable: bool,
}

/// 三步向导的只读目录扫描结果；不包含快照内容、URL 或凭据。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DirectoryScan {
  pub(crate) kind: DirectoryScanKind,
  pub(crate) snapshot_id: Option<String>,
  pub(crate) history_ids: Vec<String>,
  pub(crate) can_publish: bool,
  pub(crate) can_pull: bool,
  pub(crate) message: String,
}

/// 目录扫描的固定状态，不让前端根据自由文本推断权限。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DirectoryScanKind {
  Empty,
  Ready,
  History,
  Foreign,
  Invalid,
  Unverified,
}

/// 仅用于内部区分列表不可用、响应不完整与网络错误。
/// @since Beta v0.14.2
enum DirectoryListingError {
  Unsupported,
  Invalid,
  Fixed(&'static str),
}

/// 一个直接响应的最小 DAV 事实集合。
/// @since Beta v0.14.2
struct ParsedDirectoryResponse {
  href: String,
  collection: bool,
}

/// 一个成功 propstat 里的资源类型属性。
/// @since Beta v0.14.2
struct ParsedPropstat {
  collection: bool,
}

/// 仅在数据和独立清单均读回并校验后才返回；current 未确认也可按此 ID 恢复数据。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublishOutcome {
  pub(crate) snapshot_id: String,
  historical_verified: bool,
  pub(crate) current_confirmed: bool,
  current_issue: Option<CurrentIssue>,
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

/// 只识别固定的 v3 清单版本字段，不要求未来版本沿用现有字段。
///
/// @since Beta v0.14.2
#[derive(Deserialize)]
struct ManifestVersion {
  format_version: u64,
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
  Upload { previous_etag: Option<HeaderValue>, snapshot_id: String, pointer: Vec<u8> },
}

/// 用于校验清单与快照的版本配对；无需在网络层解码记录。
///
/// @since Beta v0.14.2
#[derive(Deserialize)]
struct PayloadVersion {
  version: u64,
}

/// 已限制长度的 HTTP 响应及其强 ETag 候选值。
///
/// @since Beta v0.14.2
struct Resource {
  bytes: Vec<u8>,
  etag: Option<HeaderValue>,
  last_modified: Option<String>,
}

/// 仅在一次操作期间持有连接信息和认证凭证。
///
/// @since Beta v0.14.2
struct Webdav {
  base: Url,
  client: Client,
  username: String,
  password: Zeroizing<String>,
}

/// 校验目录地址，拒绝所有 URL 内认证信息、查询、片段及未明确允许的 HTTP。
///
/// @since Beta v0.14.2
pub(crate) fn parse_directory(address: &str, unsafe_http: bool) -> SyncResult<Url> {
  if address.is_empty()
    || address.len() > 4096
    || address != address.trim()
    || address.bytes().any(|byte| byte.is_ascii_control())
  {
    return Err(INVALID_URL);
  }
  // URL 解析器会将空 userinfo 规范化掉，故也检查原始 authority 中的 @。
  let authority = address
    .split_once("://")
    .map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or(""))
    .ok_or(INVALID_URL)?;
  if authority.contains('@') {
    return Err(INVALID_URL);
  }
  validate_raw_href_segments(address).map_err(|_| INVALID_URL)?;
  let url = Url::parse(address).map_err(|_| INVALID_URL)?;
  if !matches!(url.scheme(), "http" | "https")
    || !url.has_host()
    || !url.username().is_empty()
    || url.password().is_some()
    || url.query().is_some()
    || url.fragment().is_some()
    || url.cannot_be_a_base()
  {
    return Err(INVALID_URL);
  }
  if url.scheme() == "http" && !unsafe_http {
    return Err(INSECURE_HTTP);
  }
  Ok(url)
}

/// 校验 HTTP Basic 用户名，不允许冒号和控制字符。
///
/// @since Beta v0.14.2
pub(crate) fn validate_username(username: &str) -> SyncResult<()> {
  if username.is_empty()
    || username.len() > 1024
    || username.contains(':')
    || username.bytes().any(|byte| byte.is_ascii_control())
  {
    return Err(INVALID_CREDENTIALS);
  }
  Ok(())
}

/// 限制 HTTP Basic 密码的大小并拒绝控制字符。
///
/// @since Beta v0.14.2
pub(crate) fn validate_password(password: &str) -> SyncResult<()> {
  if password.len() > 4096 || password.bytes().any(|byte| byte.is_ascii_control()) {
    return Err(INVALID_CREDENTIALS);
  }
  Ok(())
}

/// 创建不跟随重定向、启用正常证书校验且有超时的客户端。
///
/// @since Beta v0.14.2
fn create_webdav(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
) -> SyncResult<Webdav> {
  let password = Zeroizing::new(password);
  let base = parse_directory(address, unsafe_http)?;
  validate_username(&username)?;
  validate_password(&password)?;
  let mut builder = Client::builder()
    .redirect(Policy::none())
    .retry(reqwest::retry::never())
    .connect_timeout(Duration::from_secs(15))
    .timeout(REQUEST_TIMEOUT);
  if !use_proxy {
    builder = builder.no_proxy();
  }
  let client = builder.build().map_err(|_| CLIENT_ERROR)?;
  Ok(Webdav { base, client, username, password })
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

impl Webdav {
  /// 把受控文件名作为单一路径段添加；空文件名返回以 `/` 结尾的目录 URL。
  /// 不接受服务器提供的 URL。
  ///
  /// @since Beta v0.14.2
  fn resource_url(&self, filename: &str) -> SyncResult<Url> {
    let mut url = self.base.clone();
    url.path_segments_mut().map_err(|_| INVALID_URL)?.pop_if_empty().push(filename);
    Ok(url)
  }

  /// 构造不缓存、不重定向的带认证请求。
  ///
  /// @since Beta v0.14.2
  fn request(&self, method: Method, filename: &str) -> SyncResult<reqwest::RequestBuilder> {
    Ok(
      self
        .client
        .request(method, self.resource_url(filename)?)
        .basic_auth(&self.username, Some(self.password.as_str()))
        .header(ACCEPT_ENCODING, "identity")
        .header(CACHE_CONTROL, "no-cache, no-store"),
    )
  }

  /// 首次发布时只检查目录的 HTTP 状态，不读响应体，也不据此判断写入能力。
  ///
  /// @since Beta v0.14.2
  async fn check_directory(&self) -> SyncResult<()> {
    let method = Method::from_bytes(b"PROPFIND").map_err(|_| CLIENT_ERROR)?;
    let response =
      self.request(method, "")?.header("depth", "0").send().await.map_err(network_error)?;
    match response.status() {
      StatusCode::MULTI_STATUS | StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_IMPLEMENTED => {
        Ok(())
      }
      StatusCode::NOT_FOUND | StatusCode::GONE => Err(DIRECTORY_NOT_FOUND),
      status => Err(status_error(status)),
    }
  }

  /// 读取并严格解析目标目录及其可选的直接子项；该请求只读且不会跟随服务器 href。
  ///
  /// `include_children` 仅控制固定的 Depth 0/1 请求，避免把网络请求深度暴露为自由输入。
  /// @since Beta v0.14.2
  async fn list_depth(
    &self,
    include_children: bool,
  ) -> Result<DirectoryListing, DirectoryListingError> {
    let method = Method::from_bytes(b"PROPFIND").map_err(|_| DirectoryListingError::Invalid)?;
    let response = self
      .request(method, "")
      .map_err(DirectoryListingError::Fixed)?
      .header("depth", if include_children { "1" } else { "0" })
      .header(CONTENT_TYPE, "application/xml; charset=utf-8")
      .body(r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>"#)
      .send()
      .await
      .map_err(|error| DirectoryListingError::Fixed(network_error(error)))?;
    let status = response.status();
    if status == StatusCode::MULTI_STATUS {
      let body = read_limited(response, MAX_DIRECTORY_RESPONSE_BYTES).await.map_err(|error| {
        if error == RESPONSE_TOO_LARGE {
          DirectoryListingError::Unsupported
        } else {
          DirectoryListingError::Fixed(error)
        }
      })?;
      return parse_directory_listing(&self.base, &body)
        .map_err(|_| DirectoryListingError::Invalid);
    }
    match status {
      StatusCode::METHOD_NOT_ALLOWED
      | StatusCode::NOT_IMPLEMENTED
      | StatusCode::BAD_REQUEST
      | StatusCode::NOT_ACCEPTABLE
      | StatusCode::UNSUPPORTED_MEDIA_TYPE => Err(DirectoryListingError::Unsupported),
      StatusCode::NOT_FOUND | StatusCode::GONE => {
        Err(DirectoryListingError::Fixed(DIRECTORY_NOT_FOUND))
      }
      StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(DirectoryListingError::Fixed(AUTH)),
      status if status.is_redirection() => Err(DirectoryListingError::Fixed(REDIRECT)),
      _ => Err(DirectoryListingError::Fixed(status_error(status))),
    }
  }

  /// 读取并严格解析目标目录及其直接子项；该请求只读且不会跟随服务器 href。
  /// @since Beta v0.14.2
  async fn list_depth_one(&self) -> Result<DirectoryListing, DirectoryListingError> {
    self.list_depth(true).await
  }

  /// 读取一个文件；404 与其他错误明确区分，响应大小受到限制。
  ///
  /// @since Beta v0.14.2
  async fn get(&self, filename: &str, limit: usize) -> SyncResult<Option<Resource>> {
    let response = self.request(Method::GET, filename)?.send().await.map_err(network_error)?;
    if response.status() == StatusCode::NOT_FOUND {
      return Ok(None);
    }
    if response.status() != StatusCode::OK {
      return Err(status_error(response.status()));
    }
    let etag = strong_etag(response.headers());
    let last_modified = normalized_last_modified(response.headers());
    let bytes = read_limited(response, limit).await?;
    Ok(Some(Resource { bytes, etag, last_modified }))
  }

  /// 仅请求创建 UUID 对象；冲突时不重试，也不降级为无条件写入。
  ///
  /// @since Beta v0.14.2
  async fn put_new(&self, filename: &str, body: Vec<u8>) -> SyncResult<()> {
    let status = self.put(filename, body, (IF_NONE_MATCH, HeaderValue::from_static("*"))).await?;
    if put_succeeded(status) {
      Ok(())
    } else if status == StatusCode::PRECONDITION_FAILED {
      Err(OBJECT_EXISTS)
    } else {
      Err(status_error(status))
    }
  }

  /// 使用指定条件发送 PUT；只读取状态，丢弃服务端响应体。
  /// 调用方根据阶段解释请求失败是否意味着发布结果未知。
  ///
  /// @since Beta v0.14.2
  async fn put(
    &self,
    filename: &str,
    body: Vec<u8>,
    condition: (HeaderName, HeaderValue),
  ) -> SyncResult<StatusCode> {
    let response = self
      .request(Method::PUT, filename)?
      .header(condition.0, condition.1)
      .header(CONTENT_TYPE, "application/json")
      .body(body)
      .send()
      .await
      .map_err(network_error)?;
    Ok(response.status())
  }
}

/// 返回不包含 URL 或底层错误文本的网络错误。
///
/// @since Beta v0.14.2
fn network_error(error: reqwest::Error) -> &'static str {
  if error.is_timeout() { TIMEOUT } else { NETWORK }
}

/// 将响应的 HTTP 修改时间规范化为 RFC3339；缺失或无效时不臆测时间。
/// @since Beta v0.14.2
fn normalized_last_modified(headers: &HeaderMap) -> Option<String> {
  let value = headers.get(LAST_MODIFIED)?.to_str().ok()?;
  DateTime::parse_from_rfc2822(value)
    .or_else(|_| DateTime::parse_from_rfc3339(value))
    .ok()
    .map(|date| date.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Secs, true))
}

/// 把 HTTP 状态映射为不含地址和响应正文的固定错误。
///
/// @since Beta v0.14.2
fn status_error(status: StatusCode) -> &'static str {
  match status {
    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => AUTH,
    status if status.is_redirection() => REDIRECT,
    _ => HTTP_ERROR,
  }
}

/// 把目录列表内部状态转换成直接列表命令的脱敏错误。
/// @since Beta v0.14.2
fn directory_listing_error(error: DirectoryListingError) -> String {
  directory_listing_error_static(error).to_owned()
}

/// 目录列表错误的固定字符串映射。
/// @since Beta v0.14.2
fn directory_listing_error_static(error: DirectoryListingError) -> &'static str {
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
  let history_ids =
    listing.as_ref().map(|listing| recognized_history_ids(&listing.entries)).unwrap_or_default();

  if current_invalid {
    return Ok(DirectoryScan {
      kind: DirectoryScanKind::Invalid,
      snapshot_id: current_snapshot_id,
      history_ids,
      can_publish: false,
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
      snapshot_id: Some(metadata.snapshot_id),
      history_ids,
      can_publish,
      can_pull: true,
      message,
    });
  }

  match listing {
    Some(listing) if listing.entries.is_empty() => Ok(DirectoryScan {
      kind: DirectoryScanKind::Empty,
      snapshot_id: None,
      history_ids,
      can_publish: true,
      can_pull: false,
      message: "目录为空，可以首次上传。".to_owned(),
    }),
    Some(_) => {
      let history_only = !history_ids.is_empty();
      Ok(DirectoryScan {
        kind: if history_only { DirectoryScanKind::History } else { DirectoryScanKind::Foreign },
        snapshot_id: None,
        history_ids,
        can_publish: false,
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
      history_ids,
      can_publish: false,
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

/// 解析 WebDAV 多状态响应；只接受 DAV 命名空间和可证明的直接子项。
/// @since Beta v0.14.2
fn parse_directory_listing(base: &Url, body: &[u8]) -> Result<DirectoryListing, ()> {
  let mut reader = NsReader::from_reader(Cursor::new(body));
  reader.config_mut().trim_text(false);
  reader.config_mut().check_end_names = true;
  reader.config_mut().check_comments = true;
  reader.resolver_mut().set_max_namespace_bindings(16);
  let mut buffer = Vec::new();
  let mut saw_root = false;
  let mut root_closed = false;
  let mut responses = Vec::new();

  loop {
    let event = reader.read_event_into(&mut buffer).map_err(|_| ())?;
    match event {
      Event::Decl(_) if !saw_root => {}
      Event::Eof if root_closed => break,
      Event::Text(text) if root_closed && text.as_ref().trim().is_empty() => {}
      Event::Comment(_) if root_closed => {}
      Event::Start(start) => {
        if root_closed {
          return Err(());
        }
        let local = dav_element_name(&reader, start.name())?;
        validate_element_attributes(&start)?;
        if !saw_root {
          if local != "multistatus" {
            return Err(());
          }
          saw_root = true;
        } else if local == "response" {
          if responses.len() >= MAX_DIRECTORY_RESPONSES {
            return Err(());
          }
          responses.push(parse_directory_response(&mut reader, start.into_owned(), &mut buffer)?);
        } else {
          return Err(());
        }
      }
      Event::End(end) => {
        if root_closed {
          return Err(());
        }
        let local = dav_element_name(&reader, end.name())?;
        if !saw_root || local != "multistatus" {
          return Err(());
        }
        root_closed = true;
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      Event::Decl(_) => return Err(()),
      Event::Eof => return Err(()),
      Event::Empty(_)
      | Event::Text(_)
      | Event::CData(_)
      | Event::PI(_)
      | Event::DocType(_)
      | Event::GeneralRef(_) => return Err(()),
    }
    buffer.clear();
  }
  if !saw_root || responses.is_empty() {
    return Err(());
  }

  let mut self_seen = false;
  let mut entries = BTreeMap::new();
  for response in responses {
    match resolve_listing_href(base, &response.href)? {
      ListingTarget::SelfDirectory => {
        if self_seen || !response.collection {
          return Err(());
        }
        self_seen = true;
      }
      ListingTarget::Child { name, selectable } => {
        if let Some(previous) = entries.insert(name, (response.collection, selectable))
          && previous != (response.collection, selectable)
        {
          return Err(());
        }
      }
    }
  }
  if !self_seen {
    return Err(());
  }
  let entries = entries
    .into_iter()
    .map(|(name, (collection, selectable))| DirectoryEntry { name, collection, selectable })
    .collect::<Vec<_>>();
  let directories = entries
    .iter()
    .filter(|entry| entry.collection && entry.selectable)
    .map(|entry| entry.name.clone())
    .collect();
  Ok(DirectoryListing { entries, directories })
}

/// 读取一个 response，并要求 href 和唯一成功 propstat 均存在。
/// @since Beta v0.14.2
fn parse_directory_response<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<ParsedDirectoryResponse, ()> {
  let mut href = None;
  let mut propstat = None;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name())?;
        validate_element_attributes(&start)?;
        match local {
          "href" if href.is_none() => {
            href = Some(read_text_element(reader, "href", start.into_owned(), buffer)?);
          }
          "propstat" => {
            if let Some(parsed) = parse_propstat(reader, start.into_owned(), buffer)? {
              if propstat.is_some() {
                return Err(());
              }
              propstat = Some(parsed);
            }
          }
          _ => return Err(()),
        }
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "response" {
          return Err(());
        }
        let href = href.ok_or(())?;
        let propstat = propstat.ok_or(())?;
        return Ok(ParsedDirectoryResponse { href, collection: propstat.collection });
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 读取 propstat 的 200 状态和 DAV resourcetype 属性。
/// @since Beta v0.14.2
fn parse_propstat<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<Option<ParsedPropstat>, ()> {
  let mut prop = None;
  let mut status = None;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name())?;
        validate_element_attributes(&start)?;
        match local {
          "prop" if prop.is_none() => {
            prop = Some(parse_prop(reader, start.into_owned(), buffer)?);
          }
          "status" if status.is_none() => {
            status = Some(read_text_element(reader, "status", start.into_owned(), buffer)?);
          }
          _ => return Err(()),
        }
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "propstat" {
          return Err(());
        }
        let status = status.ok_or(())?;
        let resource_type = prop.ok_or(())?;
        return Ok(if is_success_status(&status) {
          resource_type.map(|collection| ParsedPropstat { collection })
        } else {
          None
        });
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 读取 DAV 属性，只关心 resourcetype/collection，其余 DAV 属性安全跳过。
/// @since Beta v0.14.2
fn parse_prop<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<Option<bool>, ()> {
  let mut resource_type_seen = false;
  let mut collection = false;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name()).ok();
        validate_element_attributes(&start)?;
        if local == Some("resourcetype") {
          if resource_type_seen {
            return Err(());
          }
          resource_type_seen = true;
          collection = parse_resource_type(reader, start.into_owned(), buffer)?;
        } else {
          skip_dav_element(reader, start.into_owned(), buffer)?;
        }
      }
      Event::Empty(empty) => {
        if dav_element_name(reader, empty.name()).ok() == Some("resourcetype") {
          if resource_type_seen {
            return Err(());
          }
          validate_element_attributes(&empty)?;
          resource_type_seen = true;
        } else {
          validate_element_attributes(&empty)?;
        }
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "prop" {
          return Err(());
        }
        return Ok(resource_type_seen.then_some(collection));
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 识别空的或含 collection 的 DAV resourcetype。
/// @since Beta v0.14.2
fn parse_resource_type<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<bool, ()> {
  let mut collection = false;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name())?;
        validate_element_attributes(&start)?;
        if local != "collection" || collection {
          return Err(());
        }
        collection = true;
        ensure_empty_element(reader, "collection", start.into_owned(), buffer)?;
      }
      Event::Empty(empty) => {
        if dav_element_name(reader, empty.name())? != "collection" || collection {
          return Err(());
        }
        validate_element_attributes(&empty)?;
        collection = true;
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "resourcetype" {
          return Err(());
        }
        return Ok(collection);
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 跳过任意 DAV 属性，同时继续验证命名空间、属性和 XML 嵌套。
/// @since Beta v0.14.2
fn skip_dav_element<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<(), ()> {
  let mut depth = 1usize;
  while depth > 0 {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        validate_element_attributes(&start)?;
        depth = depth.checked_add(1).ok_or(())?;
        if depth > MAX_DIRECTORY_XML_DEPTH {
          return Err(());
        }
      }
      Event::Empty(empty) => {
        validate_element_attributes(&empty)?;
      }
      Event::End(end) => {
        let _ = end;
        depth -= 1;
      }
      Event::Text(_) | Event::CData(_) | Event::Comment(_) => {}
      Event::GeneralRef(reference) => {
        decode_general_reference(reference.as_ref())?;
      }
      Event::Decl(_) | Event::PI(_) | Event::DocType(_) | Event::Eof => return Err(()),
    }
    buffer.clear();
  }
  Ok(())
}

/// 确保一个非空 Start 元素立即闭合且不含内容。
/// @since Beta v0.14.2
fn ensure_empty_element<R: BufRead>(
  reader: &mut NsReader<R>,
  expected: &str,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<(), ()> {
  match reader.read_event_into(buffer).map_err(|_| ())? {
    Event::End(end) if dav_element_name(reader, end.name())? == expected => Ok(()),
    _ => Err(()),
  }
}

/// 读取只允许文本、CDATA 和 XML 预定义/数字引用的元素内容。
/// @since Beta v0.14.2
fn read_text_element<R: BufRead>(
  reader: &mut NsReader<R>,
  expected: &str,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<String, ()> {
  let mut text = String::new();
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Text(value) => text.push_str(unescape_xml(value.as_ref()).map_err(|_| ())?.as_ref()),
      Event::CData(value) => text.push_str(value.as_ref()),
      Event::GeneralRef(reference) => text.push_str(&decode_general_reference(reference.as_ref())?),
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != expected {
          return Err(());
        }
        return Ok(text.trim().to_owned());
      }
      Event::Comment(_) => return Err(()),
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 只允许 XML 预定义和数字字符引用，拒绝 DTD 自定义实体。
/// @since Beta v0.14.2
fn decode_general_reference(reference: &str) -> Result<String, ()> {
  let wrapped = format!("&{reference};");
  Ok(unescape_xml(&wrapped).map_err(|_| ())?.into_owned())
}

/// 检查元素命名空间必须是 DAV:，同时拒绝未知属性和外部命名空间声明。
/// @since Beta v0.14.2
fn dav_element_name<'a, R>(reader: &NsReader<R>, name: QName<'a>) -> Result<&'a str, ()> {
  let (namespace, local) = reader.resolver().resolve_element(name);
  if !matches!(namespace, ResolveResult::Bound(value) if value.into_inner() == DAV_NAMESPACE) {
    return Err(());
  }
  Ok(local.into_inner())
}

/// DAV PROPFIND 属性默认不需要任何业务属性；只接受 DAV: 或清空默认命名空间声明。
/// @since Beta v0.14.2
fn validate_element_attributes(start: &BytesStart<'_>) -> Result<(), ()> {
  for attribute in start.attributes() {
    let attribute = attribute.map_err(|_| ())?;
    if attribute.key.as_namespace_binding().is_none()
      && attribute.key.local_name().as_ref() == "base"
    {
      return Err(());
    }
    attribute.normalized_value(XmlVersion::Implicit1_0).map_err(|_| ())?;
  }
  Ok(())
}

/// WebDAV status 元素必须是 HTTP 200 成功 propstat。
/// @since Beta v0.14.2
fn is_success_status(status: &str) -> bool {
  let mut parts = status.split_whitespace();
  matches!((parts.next(), parts.next()), (Some(version), Some("200")) if version.starts_with("HTTP/"))
}

/// href 解析后的安全目标，只允许目标自身或一个直接子路径。
/// @since Beta v0.14.2
enum ListingTarget {
  SelfDirectory,
  Child { name: String, selectable: bool },
}

/// 验证 href 原始路径中的点段、编码分隔符及控制字符，再解析同源 URL。
/// @since Beta v0.14.2
fn resolve_listing_href(base: &Url, href: &str) -> Result<ListingTarget, ()> {
  if href.is_empty()
    || href.len() > 4096
    || href.bytes().any(|byte| byte.is_ascii_control())
    || href.starts_with("//")
    || href.contains('?')
    || href.contains('#')
  {
    return Err(());
  }
  validate_raw_href_segments(href)?;

  let mut base_directory = base.clone();
  if !base_directory.path().ends_with('/') {
    let path = format!("{}/", base_directory.path());
    base_directory.set_path(&path);
  }
  let resolved = if href.contains("://") {
    Url::parse(href).map_err(|_| ())?
  } else {
    base_directory.join(href).map_err(|_| ())?
  };
  if !resolved.username().is_empty()
    || resolved.password().is_some()
    || resolved.query().is_some()
    || resolved.fragment().is_some()
    || resolved.origin() != base.origin()
  {
    return Err(());
  }

  // Validate decoded segments, but authorize the exact serialized paths actually requested.
  decode_url_path_segments(base.path())?;
  let decoded = decode_url_path_segments(resolved.path())?;
  let base_path = base.path().trim_end_matches('/');
  let resolved_path = resolved.path().strip_suffix('/').unwrap_or(resolved.path());
  if resolved_path == base_path {
    return Ok(ListingTarget::SelfDirectory);
  }
  let prefix = format!("{base_path}/");
  let terminal = resolved_path.strip_prefix(&prefix).ok_or(())?;
  if terminal.is_empty() || terminal.contains('/') {
    return Err(());
  }
  let name = decoded.last().cloned().ok_or(())?;
  let selectable = encode_directory_name(&name) == terminal
    && name.trim_matches(|ch: char| ch.is_whitespace() || ch == '\u{feff}') == name
    && !name.contains(['?', '#']);
  Ok(ListingTarget::Child { name, selectable })
}

/// 在 Url::join 之前检查原始 href，防止标准化隐藏 dot-segment 或双重编码。
/// @since Beta v0.14.2
fn validate_raw_href_segments(href: &str) -> Result<(), ()> {
  let path = if let Some(scheme_end) = href.find("://") {
    let authority_start = scheme_end + 3;
    let path_start = href[authority_start..].find('/').map(|index| authority_start + index);
    path_start.map(|index| &href[index..]).unwrap_or("")
  } else {
    href
  };
  for raw in path.split('/') {
    if raw.is_empty() {
      continue;
    }
    let decoded = decode_path_segment(raw)?;
    if decoded == "." || decoded == ".." {
      return Err(());
    }
  }
  Ok(())
}

/// 将 URL 路径按原始段解码一次，并拒绝空的内部段和危险字符。
/// @since Beta v0.14.2
fn decode_url_path_segments(path: &str) -> Result<Vec<String>, ()> {
  let mut segments = Vec::new();
  let trimmed = path.strip_prefix('/').ok_or(())?;
  let segment_count = trimmed.split('/').count();
  for (index, raw) in trimmed.split('/').enumerate() {
    if raw.is_empty() {
      if index + 1 == segment_count {
        continue;
      }
      return Err(());
    }
    segments.push(decode_path_segment(raw)?);
  }
  Ok(segments)
}

/// 只解码一层百分号编码，拒绝 slash/backslash、dot、控制字符和双编码危险序列。
/// @since Beta v0.14.2
fn decode_path_segment(raw: &str) -> Result<String, ()> {
  let bytes = raw.as_bytes();
  for (index, byte) in bytes.iter().enumerate() {
    if *byte == b'%'
      && (index + 2 >= bytes.len()
        || !bytes[index + 1].is_ascii_hexdigit()
        || !bytes[index + 2].is_ascii_hexdigit())
    {
      return Err(());
    }
  }
  let decoded = percent_decode_str(raw).decode_utf8().map_err(|_| ())?.into_owned();
  if decoded.is_empty()
    || decoded == "."
    || decoded == ".."
    || decoded.contains('/')
    || decoded.contains('\\')
    || decoded.contains(';')
    || decoded.chars().any(char::is_control)
  {
    return Err(());
  }
  if decoded
    .as_bytes()
    .windows(3)
    .any(|part| part[0] == b'%' && part[1].is_ascii_hexdigit() && part[2].is_ascii_hexdigit())
  {
    return Err(());
  }
  Ok(decoded)
}

/// 与目录输入的 encodeURIComponent 保持一致，只返回能准确重组的选择项。
/// @since Beta v0.14.2
fn encode_directory_name(name: &str) -> String {
  let mut encoded = String::new();
  for byte in name.bytes() {
    if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
      encoded.push(char::from(byte));
    } else {
      encoded.push_str(&format!("%{byte:02X}"));
    }
  }
  encoded
}

/// 从直接子项中识别安全 UUIDv4 历史清单候选，并稳定排序去重。
/// @since Beta v0.14.2
fn recognized_history_ids(entries: &[DirectoryEntry]) -> Vec<String> {
  let mut ids = HashSet::new();
  for entry in entries {
    if entry.collection {
      continue;
    }
    if let Some(id) = history_id_from_name(&entry.name) {
      ids.insert(id);
    }
  }
  let mut ids = ids.into_iter().collect::<Vec<_>>();
  ids.sort_unstable();
  ids
}

/// 仅识别固定前后缀和标准小写 UUIDv4 的历史清单名称。
/// @since Beta v0.14.2
fn history_id_from_name(name: &str) -> Option<String> {
  let id = name.strip_prefix("teyvatguide-sync-")?.strip_suffix(".manifest.json")?;
  parse_snapshot_id(id).map(|_| id.to_owned())
}

/// 限制实际读取的响应大小，也拒绝声明长度过大的响应。
///
/// @since Beta v0.14.2
async fn read_limited(mut response: Response, limit: usize) -> SyncResult<Vec<u8>> {
  if response.content_length().is_some_and(|length| length > limit as u64) {
    return Err(RESPONSE_TOO_LARGE);
  }
  let mut bytes = Vec::new();
  while let Some(chunk) = response.chunk().await.map_err(network_error)? {
    if bytes.len().saturating_add(chunk.len()) > limit {
      return Err(RESPONSE_TOO_LARGE);
    }
    bytes.extend_from_slice(&chunk);
  }
  Ok(bytes)
}

/// 仅接受单个、合法的强 ETag；弱 ETag 不可用于并发写入保护。
///
/// @since Beta v0.14.2
fn strong_etag(headers: &HeaderMap) -> Option<HeaderValue> {
  let all_values = headers.get_all(ETAG);
  let mut values = all_values.iter();
  let value = values.next()?;
  if values.next().is_some() {
    return None;
  }
  let bytes = value.as_bytes();
  if bytes.len() < 2 || bytes[0] != b'"' || bytes[bytes.len() - 1] != b'"' {
    return None;
  }
  if !bytes[1..bytes.len() - 1]
    .iter()
    .all(|byte| *byte == 0x21 || (0x23..=0x7e).contains(byte) || *byte >= 0x80)
  {
    return None;
  }
  Some(value.clone())
}

/// 判断 PUT 成功状态，拒绝其他状态和所有重定向。
///
/// @since Beta v0.14.2
fn put_succeeded(status: StatusCode) -> bool {
  matches!(status, StatusCode::OK | StatusCode::CREATED | StatusCode::NO_CONTENT)
}

/// 仅当写入结果与预期的条件行为矛盾时报告不兼容；其余 HTTP 错误保留原分类。
/// @since Beta v0.14.2
fn probe_put_error(status: StatusCode) -> &'static str {
  if put_succeeded(status) || status == StatusCode::PRECONDITION_FAILED {
    UNSUPPORTED
  } else {
    status_error(status)
  }
}

/// 计算小写 SHA-256 摘要。
///
/// @since Beta v0.14.2
fn digest(bytes: &[u8]) -> String {
  hex::encode(Sha256::digest(bytes))
}

/// 只允许标准小写 UUIDv4 标识作为输入，不接受路径、编码别名或其他 UUID 版本。
///
/// @since Beta v0.14.2
fn parse_snapshot_id(id: &str) -> Option<Uuid> {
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
fn snapshot_filename(id: Uuid) -> String {
  format!("teyvatguide-sync-{id}.json")
}

/// 由已生成或验证的 UUID 构造与数据同 ID 的独立历史清单名。
///
/// @since Beta v0.14.2
fn manifest_filename(id: Uuid) -> String {
  format!("teyvatguide-sync-{id}.manifest.json")
}

/// 先识别清单版本，再严格校验 ID、受控文件名、字节长度与摘要。
/// 历史清单还必须绑定请求的 ID。
///
/// @since Beta v0.14.2
fn parse_metadata(bytes: &[u8], expected_id: Option<Uuid>) -> SyncResult<SnapshotMetadata> {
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
fn validate_payload_version(snapshot: &str) -> SyncResult<u64> {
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
async fn verified_snapshot_resource(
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
async fn verified_snapshot(webdav: &Webdav, metadata: &SnapshotMetadata) -> SyncResult<String> {
  let resource = verified_snapshot_resource(webdav, metadata).await?;
  String::from_utf8(resource.bytes).map_err(|_| INTEGRITY)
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

/// 保证 current 被替换后，同一份已校验数据仍可从独立清单找到。
/// @since Beta v0.14.2
async fn verify_history_manifest(webdav: &Webdav, current: &SnapshotMetadata) -> SyncResult<()> {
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

/// 只读预检：核对已有 v3 快照及独立清单，只保留同一次读取的 ETag。
///
/// @since Beta v0.14.2
async fn preflight_publish(
  webdav: &Webdav,
  expected_empty: Option<bool>,
  with_fingerprint: bool,
) -> SyncResult<PreflightPublish> {
  if let Some(resource) = webdav.get(CURRENT_FILE, MAX_METADATA_BYTES).await? {
    if expected_empty == Some(true) {
      return Err(DIRECTORY_CHANGED);
    }
    let metadata = parse_metadata(&resource.bytes, None)?;
    let etag = resource.etag.ok_or(UNSUPPORTED)?;
    // 保持失败关闭：已有快照损坏时不覆盖其指针，也不尝试修复。
    let snapshot = verified_snapshot(webdav, &metadata).await?;
    let current_fingerprint = if expected_empty == Some(false) && with_fingerprint {
      Some(validate_snapshot_fingerprint(&snapshot).map_err(|_| INTEGRITY)?)
    } else {
      if expected_empty == Some(false) && !validate_snapshot_for_directory(&snapshot) {
        return Err(INTEGRITY);
      }
      None
    };
    verify_history_manifest(webdav, &metadata).await?;
    Ok(PreflightPublish {
      previous_etag: Some(etag),
      current_metadata: Some(metadata),
      current_fingerprint,
    })
  } else {
    if expected_empty == Some(false) {
      return Err(DIRECTORY_CHANGED);
    }
    if expected_empty == Some(true) {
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
async fn upload_history(webdav: &Webdav, snapshot: String) -> SyncResult<(String, Vec<u8>)> {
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
  Ok((metadata.snapshot_id, pointer))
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

/// ID 拉取只在独立清单确实返回 404 时改读同 ID 的 current，仍须完整校验数据。
///
/// @since Beta v0.14.2
async fn download_inner(webdav: Webdav, id: Option<Uuid>) -> SyncResult<DownloadedSnapshot> {
  let metadata = match id {
    Some(id) => match webdav.get(&manifest_filename(id), MAX_METADATA_BYTES).await? {
      Some(resource) => parse_metadata(&resource.bytes, Some(id))?,
      None => read_current_metadata(&webdav, Some(id)).await?.ok_or(HISTORY_NOT_FOUND)?,
    },
    None => read_current_metadata(&webdav, None).await?.ok_or(NOT_FOUND)?,
  };
  let snapshot = verified_snapshot(&webdav, &metadata).await?;
  Ok(DownloadedSnapshot {
    snapshot,
    source: SnapshotSource { snapshot_id: metadata.snapshot_id, sha256: metadata.sha256 },
  })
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
    false,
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
  expected_empty: bool,
  load_snapshot: impl Future<Output = Result<PreparedSnapshot, String>>,
) -> Result<PublishOutcome, String> {
  upload_snapshot_inner_with_payload(
    address,
    username,
    password,
    use_proxy,
    unsafe_http,
    Some(expected_empty),
    true,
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
  expected_empty: Option<bool>,
  deduplicate: bool,
  load_snapshot: impl Future<Output = Result<SnapshotPayload, String>>,
) -> Result<PublishOutcome, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  let deadline = Instant::now() + OPERATION_TIMEOUT;
  let plan = timeout_at(deadline, async {
    let preflight =
      preflight_publish(&webdav, expected_empty, deduplicate).await.map_err(str::to_string)?;
    let payload = load_snapshot.await?;
    let (snapshot, local_fingerprint) = match payload {
      #[cfg(test)]
      SnapshotPayload::Plain(snapshot) => (snapshot, None),
      SnapshotPayload::Prepared(prepared) => (prepared.snapshot, Some(prepared.fingerprint)),
    };
    if snapshot.len() > MAX_SNAPSHOT_BYTES {
      return Err(TOO_LARGE.to_string());
    }
    if expected_empty == Some(true) {
      preflight_publish(&webdav, Some(true), false).await.map_err(str::to_string)?;
    }
    if let (Some(local_fingerprint), Some(remote_fingerprint)) =
      (local_fingerprint.as_ref(), preflight.current_fingerprint.as_ref())
    {
      if local_fingerprint.matches(remote_fingerprint) {
        confirm_current_unchanged(&webdav, &preflight, deadline).await.map_err(str::to_string)?;
        let snapshot_id = preflight
          .current_metadata
          .as_ref()
          .ok_or_else(|| DIRECTORY_CHANGED.to_owned())?
          .snapshot_id
          .clone();
        return Ok(PublishPlan::Unchanged(PublishOutcome {
          snapshot_id,
          historical_verified: true,
          current_confirmed: true,
          current_issue: None,
          unchanged: Some(true),
        }));
      }
    }
    let (snapshot_id, pointer) = upload_history(&webdav, snapshot).await.map_err(str::to_string)?;
    Ok(PublishPlan::Upload { previous_etag: preflight.previous_etag, snapshot_id, pointer })
  })
  .await
  .map_err(|_| TIMEOUT.to_string())??;
  let (previous_etag, snapshot_id, pointer) = match plan {
    PublishPlan::Unchanged(outcome) => return Ok(outcome),
    PublishPlan::Upload { previous_etag, snapshot_id, pointer } => {
      (previous_etag, snapshot_id, pointer)
    }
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
    snapshot_id,
    historical_verified: true,
    current_confirmed: current_issue.is_none(),
    current_issue,
    unchanged: None,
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
) -> Result<DownloadedSnapshot, String> {
  let id = match snapshot_id {
    Some(id) => Some(parse_snapshot_id(&id).ok_or(INVALID_SNAPSHOT_ID)?),
    None => None,
  };
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  timeout(OPERATION_TIMEOUT, download_inner(webdav, id))
    .await
    .map_err(|_| TIMEOUT.to_string())?
    .map_err(str::to_string)
}

/// 读取单个历史 ID 的清单与数据对象，并在同一次校验后生成概要。
/// @since Beta v0.14.2
async fn snapshot_summary_inner(
  webdav: &Webdav,
  snapshot_id: &str,
  id: Uuid,
) -> Result<SnapshotSummary, String> {
  let metadata =
    match webdav.get(&manifest_filename(id), MAX_METADATA_BYTES).await.map_err(str::to_owned)? {
      Some(resource) => parse_metadata(&resource.bytes, Some(id)).map_err(str::to_owned)?,
      None => read_current_metadata(webdav, Some(id))
        .await
        .map_err(str::to_owned)?
        .ok_or_else(|| HISTORY_NOT_FOUND.to_owned())?,
    };
  let resource = verified_snapshot_resource(webdav, &metadata).await.map_err(str::to_owned)?;
  let snapshot = String::from_utf8(resource.bytes).map_err(|_| INTEGRITY.to_owned())?;
  let counts = validate_snapshot_counts(&snapshot)?;
  Ok(SnapshotSummary {
    snapshot_id: snapshot_id.to_owned(),
    modified_at: resource.last_modified,
    byte_length: Some(metadata.byte_length),
    counts: Some(counts),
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
) -> Result<Vec<SnapshotSummary>, String> {
  let mut summaries = Vec::with_capacity(snapshot_ids.len());
  for (snapshot_id, id) in snapshot_ids {
    let summary = match snapshot_summary_inner(webdav, snapshot_id, *id).await {
      Ok(summary) => summary,
      Err(error) if is_snapshot_summary_fatal_error(&error) => return Err(error),
      Err(error) => failed_snapshot_summary(snapshot_id, error),
    };
    summaries.push(summary);
  }
  Ok(summaries)
}

/// 只读返回指定历史快照的服务器修改时间、字节数和四表记录数量。
/// @since Beta v0.14.2
pub(crate) async fn snapshot_summaries(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  snapshot_ids: Vec<String>,
) -> Result<Vec<SnapshotSummary>, String> {
  if snapshot_ids.is_empty() || snapshot_ids.len() > 4 {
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
  timeout(OPERATION_TIMEOUT, snapshot_summaries_inner(&webdav, &parsed_ids))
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
) -> Result<PublishCheck, String> {
  let id = parse_snapshot_id(&snapshot_id).ok_or(INVALID_SNAPSHOT_ID)?;
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  timeout(OPERATION_TIMEOUT, async {
    let Some(current) = read_current_metadata(&webdav, Some(id)).await? else {
      return Ok(PublishCheck { current_confirmed: false });
    };
    verify_history_manifest(&webdav, &current).await?;
    verified_snapshot(&webdav, &current).await?;
    Ok(PublishCheck { current_confirmed: true })
  })
  .await
  .map_err(|_| TIMEOUT.to_string())?
  .map_err(str::to_string)
}

#[cfg(test)]
#[path = "../../tests/record_sync/webdav.rs"]
mod tests;

#[cfg(test)]
pub(crate) use tests::download_snapshot;
