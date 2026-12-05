//! WebDAV 快照传输：先写入并读回不可变的快照和独立清单，再条件发布 current。
//!
//! 条件写入不保证任意 WebDAV 实现原子替换 current；已知历史 ID 可绕开损坏的 current。
//!
//! HTTP 必须由调用方显式允许；它会泄露凭证和数据，也无法抵御篡改。
//! 本模块不保存凭证、不删除远程对象，也不将 URL、凭证或响应体写入错误或日志。
//! @since Beta v0.14.2

use crate::sync_data::{SNAPSHOT_V1, SNAPSHOT_V2, SNAPSHOT_V3};
use reqwest::{
  Client, Method, Response, StatusCode,
  header::{
    ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_TYPE, ETAG, HeaderMap, HeaderName, HeaderValue,
    IF_MATCH, IF_NONE_MATCH,
  },
  redirect::Policy,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{future::Future, time::Duration};
use tokio::time::{Instant, timeout, timeout_at};
use url::Url;
use uuid::Uuid;
use zeroize::Zeroizing;

const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 8 * 1024;
const MANIFEST_FORMAT_V1: u32 = 1;
const MANIFEST_FORMAT_V2: u32 = 2;
const MANIFEST_FORMAT_V3: u32 = 3;
const CURRENT_FILE: &str = "teyvatguide-sync-current.json";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
const OPERATION_TIMEOUT: Duration = Duration::from_secs(300);

const INVALID_URL: &str = "WEBDAV_INVALID_URL：请输入不含凭证、查询或片段的 HTTP(S) 目录地址";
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
const DIRECTORY_NOT_FOUND: &str = "WEBDAV_DIRECTORY_NOT_FOUND：远程目录不存在，请检查目录地址";
const NOT_FOUND: &str = "WEBDAV_NOT_FOUND：找不到当前快照；已有快照时，可尝试用之前的快照 ID 恢复";
const HISTORY_NOT_FOUND: &str = "WEBDAV_NOT_FOUND：找不到指定快照 ID 的历史清单";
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

type SyncResult<T> = Result<T, &'static str>;

/// 仅在数据和独立清单均读回并校验后才返回；current 未确认也可按此 ID 恢复数据。
/// @since Beta v0.14.2
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublishOutcome {
  pub(crate) snapshot_id: String,
  historical_verified: bool,
  pub(crate) current_confirmed: bool,
  current_issue: Option<CurrentIssue>,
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

/// 只识别清单版本字段，不要求未来版本沿用现有字段。
///
/// @since Beta v0.14.2
#[derive(Deserialize)]
struct ManifestVersion {
  format_version: u64,
}

/// current 和独立历史清单共用的信封；版本标记需要新版读取的记录。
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
    let bytes = read_limited(response, limit).await?;
    Ok(Some(Resource { bytes, etag }))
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
  if version.format_version == 0 {
    return Err(INVALID_METADATA);
  }
  if !matches!(
    u32::try_from(version.format_version),
    Ok(MANIFEST_FORMAT_V1 | MANIFEST_FORMAT_V2 | MANIFEST_FORMAT_V3)
  ) {
    return Err(VERSION_UNSUPPORTED);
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

/// 按记录版本选择清单版本，拒绝畸形或未知版本，不访问业务字段。
///
/// @since Beta v0.14.2
fn manifest_version_for_payload(snapshot: &str) -> SyncResult<u32> {
  if !snapshot.trim_start().starts_with('{') {
    return Err(INTEGRITY);
  }
  let version: PayloadVersion = serde_json::from_str(snapshot).map_err(|_| INTEGRITY)?;
  match version.version {
    SNAPSHOT_V1 => Ok(MANIFEST_FORMAT_V1),
    SNAPSHOT_V2 => Ok(MANIFEST_FORMAT_V2),
    SNAPSHOT_V3 => Ok(MANIFEST_FORMAT_V3),
    0 => Err(INTEGRITY),
    _ => Err(VERSION_UNSUPPORTED),
  }
}

/// 从受限文件名读取快照，核对字节数、摘要以及清单与内容的配对版本。
///
/// @since Beta v0.14.2
async fn verified_snapshot(webdav: &Webdav, metadata: &SnapshotMetadata) -> SyncResult<String> {
  let resource = webdav.get(&metadata.snapshot_file, MAX_SNAPSHOT_BYTES).await?.ok_or(INTEGRITY)?;
  if resource.bytes.len() as u64 != metadata.byte_length
    || digest(&resource.bytes) != metadata.sha256
  {
    return Err(INTEGRITY);
  }
  let snapshot = String::from_utf8(resource.bytes).map_err(|_| INTEGRITY)?;
  if manifest_version_for_payload(&snapshot)? != metadata.format_version {
    return Err(INTEGRITY);
  }
  Ok(snapshot)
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

/// 只读预检：核对已有快照及独立清单，保留同一次读取的 ETag 和格式。
///
/// @since Beta v0.14.2
async fn preflight_publish(webdav: &Webdav) -> SyncResult<Option<(HeaderValue, u32)>> {
  if let Some(resource) = webdav.get(CURRENT_FILE, MAX_METADATA_BYTES).await? {
    let metadata = parse_metadata(&resource.bytes, None)?;
    let etag = resource.etag.ok_or(UNSUPPORTED)?;
    // 保持失败关闭：已有快照损坏时不覆盖其指针，也不尝试修复。
    verified_snapshot(webdav, &metadata).await?;
    verify_history_manifest(webdav, &metadata).await?;
    Ok(Some((etag, metadata.format_version)))
  } else {
    webdav.check_directory().await?;
    Ok(None)
  }
}

/// 防止已经使用 v3 的目录回退到旧端可发布的格式；只更新信封版本，不投影记录。
/// @since Beta v0.14.2
fn preserve_directory_version(
  snapshot: String,
  previous_format: Option<u32>,
) -> SyncResult<(String, u32)> {
  let format = manifest_version_for_payload(&snapshot)?;
  if previous_format != Some(MANIFEST_FORMAT_V3) || format == MANIFEST_FORMAT_V3 {
    return Ok((snapshot, format));
  }
  let mut root: serde_json::Value = serde_json::from_str(&snapshot).map_err(|_| INTEGRITY)?;
  root["version"] = SNAPSHOT_V3.into();
  Ok((serde_json::to_string(&root).map_err(|_| INTEGRITY)?, MANIFEST_FORMAT_V3))
}

/// 创建并读回不可变的数据和历史清单，不触碰 current；返回已校验的 ID 和指针内容。
/// @since Beta v0.14.2
async fn upload_history(
  webdav: &Webdav,
  snapshot: String,
  format_version: u32,
) -> SyncResult<(String, Vec<u8>)> {
  probe_conditions(webdav).await?;

  let id = Uuid::new_v4();
  let metadata = SnapshotMetadata {
    format_version,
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
pub(crate) async fn upload_snapshot(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  load_snapshot: impl Future<Output = Result<String, String>>,
) -> Result<PublishOutcome, String> {
  let webdav =
    create_webdav(address, username, password, use_proxy, unsafe_http).map_err(str::to_string)?;
  let deadline = Instant::now() + OPERATION_TIMEOUT;
  let (previous_etag, snapshot_id, pointer) = timeout_at(deadline, async {
    let (previous_etag, previous_format) =
      preflight_publish(&webdav).await.map_err(str::to_string)?.unzip();
    let snapshot = load_snapshot.await?;
    if snapshot.len() > MAX_SNAPSHOT_BYTES {
      return Err(TOO_LARGE.to_string());
    }
    let (snapshot, format) =
      preserve_directory_version(snapshot, previous_format).map_err(str::to_string)?;
    if snapshot.len() > MAX_SNAPSHOT_BYTES {
      return Err(TOO_LARGE.to_string());
    }
    let (snapshot_id, pointer) =
      upload_history(&webdav, snapshot, format).await.map_err(str::to_string)?;
    Ok((previous_etag, snapshot_id, pointer))
  })
  .await
  .map_err(|_| TIMEOUT.to_string())??;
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
#[path = "../tests/record_sync/webdav.rs"]
mod tests;

#[cfg(test)]
pub(crate) use tests::download_snapshot;
