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

/// 测试沿用只返回内容的入口，生产拉取同时保留同次读取的来源。
///
/// @since Beta v0.14.2
#[cfg(test)]
pub(crate) async fn download_snapshot(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  snapshot_id: Option<String>,
) -> Result<String, String> {
  download_snapshot_with_source(address, username, password, use_proxy, unsafe_http, snapshot_id)
    .await
    .map(|downloaded| downloaded.snapshot)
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
mod tests {
  use super::*;
  use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
      Arc, Mutex,
      atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
  };

  /// 明确采用的来源必须同时绑定实际 ID 与原内容摘要。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_source_requires_same_id_and_content() {
    let source = SnapshotSource {
      snapshot_id: "11111111-1111-4111-8111-111111111111".into(),
      sha256: digest(b"original"),
    };
    assert!(source.matches(&source.snapshot_id, &source.sha256));
    assert!(!source.matches("22222222-2222-4222-8222-222222222222", &source.sha256));
    assert!(!source.matches(&source.snapshot_id, &digest(b"changed")));
  }

  /// 最新指针变化不改变已查看的来源；同 ID 历史内容变化必须被原摘要识别。
  /// @since Beta v0.14.2
  #[test]
  fn downloaded_source_stays_bound_when_current_or_history_changes() {
    let server = FakeServer::new();
    let original = transport_fixture("original");
    let id = upload_outcome(&server, &original).unwrap().snapshot_id;
    let first = run(download_snapshot_with_source(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      None,
    ))
    .unwrap();
    assert_eq!(first.snapshot, original);
    assert!(first.source.matches(&id, &digest(original.as_bytes())));
    let latest = upload_outcome(&server, &transport_fixture("new current")).unwrap();
    assert_ne!(latest.snapshot_id, id);
    let historical = run(download_snapshot_with_source(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      Some(id.clone()),
    ))
    .unwrap();
    assert_eq!(historical.snapshot, original);
    assert!(historical.source.matches(&first.source.snapshot_id, &first.source.sha256));
    let changed = transport_fixture("changed history");
    {
      let uuid = Uuid::parse_str(&id).unwrap();
      let metadata = SnapshotMetadata {
        format_version: MANIFEST_FORMAT_V1,
        snapshot_id: id.clone(),
        snapshot_file: snapshot_filename(uuid),
        byte_length: changed.len() as u64,
        sha256: digest(changed.as_bytes()),
      };
      let mut state = server.state.lock().unwrap();
      state.objects.get_mut(&metadata.snapshot_file).unwrap().bytes = changed.as_bytes().to_vec();
      state.objects.get_mut(&manifest_filename(uuid)).unwrap().bytes =
        serde_json::to_vec(&metadata).unwrap();
    }
    let rewritten = run(download_snapshot_with_source(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      Some(id),
    ))
    .unwrap();
    assert_eq!(rewritten.snapshot, changed);
    assert!(!rewritten.source.matches(&first.source.snapshot_id, &first.source.sha256));
  }

  /// 仅用于回环测试服务器的内存对象。
  ///
  /// @since Beta v0.14.2
  #[derive(Clone)]
  struct Object {
    bytes: Vec<u8>,
    revision: u64,
  }

  /// current 写入时模拟连接在不同持久化阶段断开。
  ///
  /// @since Beta v0.14.2
  #[derive(Clone, Copy)]
  enum Disconnect {
    BeforeWrite,
    AfterCommit,
    AfterTruncate,
  }

  /// 回环服务可使用长度头、连接结束或分块对响应定界。
  ///
  /// @since Beta v0.14.2
  #[derive(Clone, Copy, Default)]
  enum ResponseFraming {
    #[default]
    ContentLength,
    CloseDelimited,
    Chunked,
  }

  /// 只对指定的条件 PUT 返回合成错误，不影响其他读写路径。
  ///
  /// @since Beta v0.14.2
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  enum PutTarget {
    Current,
    DuplicateNoneMatch,
    StaleIfMatch,
    CorrectIfMatch,
  }

  /// 本地合成 WebDAV 状态；不访问用户数据或外部服务。
  ///
  /// @since Beta v0.14.2
  #[derive(Default)]
  struct ServerState {
    objects: HashMap<String, Object>,
    next_revision: u64,
    directory_status: Option<u16>,
    disconnect_current_get: bool,
    get_status_override: Option<(String, u16)>,
    requests: Vec<(String, String)>,
    saw_authenticated_directory_probe: bool,
    ignore_conditions: bool,
    weak_etag: bool,
    race_pointer: bool,
    fail_snapshot_put: bool,
    damage_manifest_write: bool,
    disconnect_pointer: Option<Disconnect>,
    disconnect_readback: bool,
    put_status_override: Option<(PutTarget, u16)>,
    current_framing: ResponseFraming,
    status_override: Option<u16>,
    request_count: usize,
    saw_basic_auth: bool,
  }

  /// 使用回环端口运行的最小合成 HTTP 服务。
  ///
  /// @since Beta v0.14.2
  struct FakeServer {
    address: SocketAddr,
    state: Arc<Mutex<ServerState>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
  }

  impl FakeServer {
    /// 启动一个仅监听本机回环地址的服务。
    ///
    /// @since Beta v0.14.2
    fn new() -> Self {
      let listener = TcpListener::bind("127.0.0.1:0").unwrap();
      let address = listener.local_addr().unwrap();
      let state = Arc::new(Mutex::new(ServerState::default()));
      let stop = Arc::new(AtomicBool::new(false));
      let thread_state = Arc::clone(&state);
      let thread_stop = Arc::clone(&stop);
      let thread = thread::spawn(move || {
        while let Ok((stream, _)) = listener.accept() {
          if thread_stop.load(Ordering::SeqCst) {
            break;
          }
          handle_connection(stream, &thread_state);
        }
      });
      Self { address, state, stop, thread: Some(thread) }
    }

    /// 返回临时服务上的测试目录地址。
    ///
    /// @since Beta v0.14.2
    fn url(&self) -> String {
      format!("http://{}/dav/", self.address)
    }
  }

  impl Drop for FakeServer {
    /// 唤醒并关闭测试服务线程。
    ///
    /// @since Beta v0.14.2
    fn drop(&mut self) {
      self.stop.store(true, Ordering::SeqCst);
      let _ = TcpStream::connect(self.address);
      if let Some(thread) = self.thread.take() {
        thread.join().unwrap();
      }
    }
  }

  /// 为合成对象生成强 ETag。
  ///
  /// @since Beta v0.14.2
  fn object_etag(object: &Object) -> String {
    format!("\"revision-{}\"", object.revision)
  }

  /// 处理合成的 GET、PROPFIND 和条件 PUT；所有远程内容均为测试数据。
  ///
  /// @since Beta v0.14.2
  fn handle_connection(mut stream: TcpStream, state: &Arc<Mutex<ServerState>>) {
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut received = Vec::new();
    let mut buffer = [0u8; 8192];
    let header_end = loop {
      let count = match stream.read(&mut buffer) {
        Ok(0) | Err(_) => return,
        Ok(count) => count,
      };
      received.extend_from_slice(&buffer[..count]);
      if let Some(index) = received.windows(4).position(|part| part == b"\r\n\r\n") {
        break index + 4;
      }
      if received.len() > 64 * 1024 {
        return;
      }
    };
    let text = String::from_utf8_lossy(&received[..header_end]);
    let mut lines = text.split("\r\n");
    let mut request_line = lines.next().unwrap().split_whitespace();
    let method = request_line.next().unwrap_or("").to_string();
    let path = request_line.next().unwrap_or("").to_string();
    let name = path.rsplit('/').next().unwrap_or("").to_string();
    let mut headers = HashMap::new();
    for line in lines {
      if let Some((name, value)) = line.split_once(':') {
        headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
      }
    }
    let body_length =
      headers.get("content-length").and_then(|value| value.parse::<usize>().ok()).unwrap_or(0);
    while received.len() - header_end < body_length {
      let count = match stream.read(&mut buffer) {
        Ok(0) | Err(_) => return,
        Ok(count) => count,
      };
      received.extend_from_slice(&buffer[..count]);
    }
    let mut body = received[header_end..header_end + body_length].to_vec();
    let (status, output, etag) = {
      let mut state = state.lock().unwrap();
      state.request_count += 1;
      state.requests.push((method.clone(), path));
      let has_test_auth =
        headers.get("authorization").is_some_and(|value| value == "Basic dXNlcjpzZWNyZXQ=");
      state.saw_basic_auth |= has_test_auth;
      if let Some(status) = state.status_override {
        (status, b"private-response-user-secret".to_vec(), None)
      } else if method == "PROPFIND" {
        state.saw_authenticated_directory_probe |=
          has_test_auth && headers.get("depth").is_some_and(|value| value == "0");
        (state.directory_status.unwrap_or(405), b"private-response-user-secret".to_vec(), None)
      } else if method == "GET" {
        if name == CURRENT_FILE && state.disconnect_current_get {
          return;
        }
        if let Some((resource, status)) = &state.get_status_override
          && resource == &name
        {
          (*status, b"private-response-user-secret".to_vec(), None)
        } else {
          match state.objects.get(&name) {
            Some(object) => {
              let tag = object_etag(object);
              let tag = if state.weak_etag { format!("W/{tag}") } else { tag };
              (200, object.bytes.clone(), Some(tag))
            }
            None => (404, Vec::new(), None),
          }
        }
      } else if method == "PUT" {
        let disconnect = if name == CURRENT_FILE { state.disconnect_pointer.take() } else { None };
        if matches!(disconnect, Some(Disconnect::BeforeWrite)) {
          return;
        }
        if name == CURRENT_FILE && state.race_pointer {
          state.race_pointer = false;
          state.next_revision += 1;
          let revision = state.next_revision;
          if let Some(object) = state.objects.get_mut(&name) {
            object.revision = revision;
          }
        }
        let is_snapshot = name.starts_with("teyvatguide-sync-")
          && !name.starts_with("teyvatguide-sync-probe-")
          && !name.ends_with(".manifest.json")
          && name != CURRENT_FILE;
        if is_snapshot && state.fail_snapshot_put {
          (507, Vec::new(), None)
        } else {
          let existing = state.objects.get(&name);
          let none_failed =
            headers.get("if-none-match").is_some_and(|value| value == "*" && existing.is_some());
          let match_failed = headers
            .get("if-match")
            .is_some_and(|value| existing.is_none_or(|object| value != &object_etag(object)));
          let override_status = state.put_status_override.and_then(|(target, status)| {
            let matches_target = if name == CURRENT_FILE {
              target == PutTarget::Current
            } else if name.starts_with("teyvatguide-sync-probe-") {
              match target {
                PutTarget::Current => false,
                PutTarget::DuplicateNoneMatch => none_failed,
                PutTarget::StaleIfMatch => match_failed,
                PutTarget::CorrectIfMatch => headers.contains_key("if-match") && !match_failed,
              }
            } else {
              false
            };
            matches_target.then_some(status)
          });
          if let Some(status) = override_status {
            state.put_status_override = None;
            (status, b"private-response-user-secret".to_vec(), None)
          } else if !state.ignore_conditions && (none_failed || match_failed) {
            (412, Vec::new(), None)
          } else {
            let created = existing.is_none();
            state.next_revision += 1;
            let revision = state.next_revision;
            if matches!(disconnect, Some(Disconnect::AfterTruncate))
              || (state.damage_manifest_write && name.ends_with(".manifest.json"))
            {
              body.truncate(body.len() / 2);
            }
            state.objects.insert(name.clone(), Object { bytes: body, revision });
            if name == CURRENT_FILE && state.disconnect_readback {
              state.disconnect_current_get = true;
            }
            if disconnect.is_some() {
              return;
            }
            (if created { 201 } else { 204 }, Vec::new(), None)
          }
        }
      } else {
        (405, Vec::new(), None)
      }
    };
    let framing = if method == "GET" && name == CURRENT_FILE && status == 200 {
      state.lock().unwrap().current_framing
    } else {
      ResponseFraming::ContentLength
    };
    let mut response = format!("HTTP/1.1 {status} Test\r\nConnection: close\r\n");
    match framing {
      ResponseFraming::ContentLength => {
        response.push_str(&format!("Content-Length: {}\r\n", output.len()));
      }
      ResponseFraming::Chunked => response.push_str("Transfer-Encoding: chunked\r\n"),
      ResponseFraming::CloseDelimited => (),
    }
    if let Some(etag) = etag {
      response.push_str(&format!("ETag: {etag}\r\n"));
    }
    if status == 302 {
      response.push_str("Location: /should-not-follow\r\n");
    }
    response.push_str("\r\n");
    if stream.write_all(response.as_bytes()).is_err() {
      return;
    }
    if matches!(framing, ResponseFraming::Chunked) {
      for chunk in output.chunks(512) {
        if write!(stream, "{:x}\r\n", chunk.len()).is_err()
          || stream.write_all(chunk).is_err()
          || stream.write_all(b"\r\n").is_err()
        {
          return;
        }
      }
      let _ = stream.write_all(b"0\r\n\r\n");
    } else {
      let _ = stream.write_all(&output);
    }
  }

  /// 在 Tauri 运行时执行单个异步测试步骤。
  ///
  /// @since Beta v0.14.2
  fn run<T>(future: impl Future<Output = T>) -> T {
    tauri::async_runtime::block_on(future)
  }

  /// 给传输测试的合成文本加上 v1 版本，业务形状另由记录层测试。
  /// @since Beta v0.14.2
  fn transport_fixture(text: &str) -> String {
    serde_json::json!({"version": 1, "test": text}).to_string()
  }

  /// 使用合成账号上传指定版本的 JSON 到本机测试服务。
  ///
  /// @since Beta v0.14.2
  fn upload_outcome(server: &FakeServer, snapshot: &str) -> Result<PublishOutcome, String> {
    run(upload_snapshot(&server.url(), "user".into(), "secret".into(), false, true, async {
      Ok(snapshot.into())
    }))
  }

  /// 仅完整确认后才把 ID 交给要求发布成功的测试。
  /// @since Beta v0.14.2
  fn upload_json(server: &FakeServer, snapshot: &str) -> Result<String, String> {
    upload_outcome(server, snapshot).map(|outcome| {
      assert!(outcome.current_confirmed);
      outcome.snapshot_id
    })
  }

  /// 以原测试文本为输入发布可验证的 v1 快照。
  /// @since Beta v0.14.2
  fn upload(server: &FakeServer, text: &str) -> Result<String, String> {
    upload_json(server, &transport_fixture(text))
  }

  /// 用与 IPC 一致的序列化检查发布结果，不让测试依赖 Rust 内部成员。
  /// @since Beta v0.14.2
  fn serialized_publish(server: &FakeServer, text: &str) -> Result<serde_json::Value, String> {
    upload_outcome(server, &transport_fixture(text))
      .map(|outcome| serde_json::to_value(outcome).unwrap())
  }

  /// 未确认 current 时，IPC 仍返回独立可恢复的新 ID，并明确原因。
  /// @since Beta v0.14.2
  fn assert_recoverable_publish(
    server: &FakeServer,
    outcome: serde_json::Value,
    issue: &str,
    payload: &str,
  ) {
    let id = outcome["snapshotId"].as_str().unwrap();
    assert_eq!(
      outcome,
      serde_json::json!({
        "snapshotId": id,
        "historicalVerified": true,
        "currentConfirmed": false,
        "currentIssue": issue
      })
    );
    assert_eq!(download_history(server, id).unwrap(), payload);
  }

  /// 测试连接失败分支；若意外轮询快照导出则立即失败。
  ///
  /// @since Beta v0.14.2
  async fn unexpected_snapshot_loader() -> Result<String, String> {
    panic!("连接预检失败时不应轮询导出")
  }

  /// 使用合成账号下载当前或指定历史快照的原始 JSON。
  ///
  /// @since Beta v0.14.2
  fn download_json(server: &FakeServer, id: Option<&str>) -> Result<String, String> {
    run(download_snapshot(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      id.map(str::to_owned),
    ))
  }

  /// 读回传输用例写入的合成文本。
  /// @since Beta v0.14.2
  fn fixture_text(snapshot: String) -> String {
    serde_json::from_str::<serde_json::Value>(&snapshot).unwrap()["test"]
      .as_str()
      .unwrap()
      .to_owned()
  }

  /// 读取 current 指向的合成文本。
  /// @since Beta v0.14.2
  fn download(server: &FakeServer) -> Result<String, String> {
    download_json(server, None).map(fixture_text)
  }

  /// 直接恢复指定历史清单的合成文本。
  /// @since Beta v0.14.2
  fn download_history(server: &FakeServer, id: &str) -> Result<String, String> {
    download_json(server, Some(id)).map(fixture_text)
  }

  /// 地址认证边界和明文授权不允许被隐式绕过。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn directory_and_transport_validation() {
    assert!(parse_directory("https://example.test/dav", false).is_ok());
    assert_eq!(parse_directory("http://127.0.0.1:8080/dav/", false).unwrap_err(), INSECURE_HTTP);
    assert!(parse_directory("http://127.0.0.1:8080/dav/", true).is_ok());
    for value in [
      "https://user:pass@example.test/dav",
      "https://@example.test/dav",
      "https://example.test/dav?token=x",
      "https://example.test/dav#fragment",
      "file:///tmp/dav",
      "https://example.test/\npath",
    ] {
      assert_eq!(parse_directory(value, true).unwrap_err(), INVALID_URL);
    }
  }

  /// 强 ETag 必须是唯一的合法实体标签。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn only_single_strong_etag_is_accepted() {
    let mut headers = HeaderMap::new();
    headers.insert(ETAG, HeaderValue::from_static("\"valid\""));
    assert!(strong_etag(&headers).is_some());
    headers.insert(ETAG, HeaderValue::from_static("W/\"weak\""));
    assert!(strong_etag(&headers).is_none());
    headers.insert(ETAG, HeaderValue::from_static("\"one\", \"two\""));
    assert!(strong_etag(&headers).is_none());
    headers.insert(ETAG, HeaderValue::from_static("\"first\""));
    headers.append(ETAG, HeaderValue::from_static("\"second\""));
    assert!(strong_etag(&headers).is_none());
  }

  /// 完成两次发布后，current 返回新快照，旧 ID 仍可恢复原内容。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn upload_download_and_previous_snapshot_remains() {
    let server = FakeServer::new();
    let old = r#"{"from":"windows","value":1}"#;
    let new = r#"{"from":"windows","value":2}"#;
    assert_eq!(download(&server).unwrap_err(), NOT_FOUND);
    let old_id = upload(&server, old).unwrap();
    assert_eq!(download(&server).unwrap(), old);
    let new_id = upload(&server, new).unwrap();
    assert_ne!(new_id, old_id);
    assert_eq!(download(&server).unwrap(), new);
    assert_eq!(download_history(&server, &old_id).unwrap(), old);
    assert_eq!(download_history(&server, &new_id).unwrap(), new);
    let state = server.state.lock().unwrap();
    assert!(state.objects.contains_key(&format!("teyvatguide-sync-{old_id}.manifest.json")));
    assert!(state.saw_basic_auth);
  }

  /// v2 数据发布使用 v2 最新及历史清单，新客户端仍能读回原 v1 历史。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn fractional_snapshot_uses_v2_manifests_and_preserves_v1_history() {
    let server = FakeServer::new();
    let old = r#"{"version":1,"tables":{}}"#;
    let new = r#"{"version":2,"tables":{}}"#;
    let first = upload_json(&server, old).unwrap();
    let next = upload_json(&server, new).unwrap();
    assert_eq!(download_json(&server, None).unwrap(), new);
    assert_eq!(download_json(&server, Some(&next)).unwrap(), new);
    assert_eq!(download_json(&server, Some(&first)).unwrap(), old);
    let state = server.state.lock().unwrap();
    let get_manifest = |name: &str| -> serde_json::Value {
      serde_json::from_slice(&state.objects[name].bytes).unwrap()
    };
    let first_manifest = manifest_filename(Uuid::parse_str(&first).unwrap());
    assert_eq!(get_manifest(&first_manifest)["format_version"], 1);
    let current = get_manifest(CURRENT_FILE);
    assert_eq!(current["format_version"], 2);
    assert_eq!(current, get_manifest(&manifest_filename(Uuid::parse_str(&next).unwrap())));
  }

  /// v3 发布使用配套的 current 和历史清单，且可继续恢复 v1、v2 历史。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_uses_paired_manifests_and_reads_old_history() {
    let server = FakeServer::new();
    let v1 = r#"{"version":1,"tables":{}}"#;
    let v2 = r#"{"version":2,"tables":{}}"#;
    let v3 = r#"{"version":3,"tables":{}}"#;
    let first = upload_json(&server, v1).unwrap();
    let second = upload_json(&server, v2).unwrap();
    let third = upload_json(&server, v3).unwrap();
    assert_eq!(download_json(&server, None).unwrap(), v3);
    for (id, version, payload) in [(&first, 1, v1), (&second, 2, v2), (&third, 3, v3)] {
      assert_eq!(download_json(&server, Some(id)).unwrap(), payload);
      let state = server.state.lock().unwrap();
      let manifest = manifest_filename(Uuid::parse_str(id).unwrap());
      let bytes = &state.objects[&manifest].bytes;
      let metadata = parse_metadata(bytes, None).unwrap();
      assert_eq!(metadata.format_version, version);
      if version == 3 {
        assert_eq!(&state.objects[CURRENT_FILE].bytes, bytes);
      }
    }
  }

  /// 已升级的目录发布普通记录时仍保留 v3，不能重新允许早期试验包发布。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_directory_keeps_its_version_when_publishing_plain_rows() {
    let server = FakeServer::new();
    let v3 = r#"{"version":3,"tables":{"test":"earlier"}}"#;
    let before = upload_json(&server, v3).unwrap();
    let simple = r#"{"version":1,"tables":{"test":"later"}}"#;
    let after = upload_json(&server, simple).unwrap();
    let current: serde_json::Value =
      serde_json::from_str(&download_json(&server, None).unwrap()).unwrap();
    assert_eq!(current, serde_json::json!({"version":3,"tables":{"test":"later"}}));
    assert_eq!(download_json(&server, Some(&before)).unwrap(), v3);
    let state = server.state.lock().unwrap();
    let manifest = manifest_filename(Uuid::parse_str(&after).unwrap());
    let stored = &state.objects[&manifest].bytes;
    assert_eq!(parse_metadata(stored, None).unwrap().format_version, MANIFEST_FORMAT_V3);
    assert_eq!(&state.objects[CURRENT_FILE].bytes, stored);
  }

  /// v3 内容与清单不匹配时，读端和发布预检均不尝试写入。
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_v3_mismatched_versions_block_all_writes() {
    for (version, wrong_version) in [(1, 3), (2, 3), (3, 1), (3, 2)] {
      let server = FakeServer::new();
      let body = format!(r#"{{"version":{version},"tables":{{}}}}"#);
      let id = upload_json(&server, &body).unwrap();
      let (previous, revision, count) = {
        let mut state = server.state.lock().unwrap();
        let mut pointer: serde_json::Value =
          serde_json::from_slice(&state.objects[CURRENT_FILE].bytes).unwrap();
        pointer["format_version"] = serde_json::json!(wrong_version);
        let previous = serde_json::to_vec(&pointer).unwrap();
        state.objects.get_mut(CURRENT_FILE).unwrap().bytes = previous.clone();
        state.requests.clear();
        (previous, state.next_revision, state.objects.len())
      };
      assert_eq!(download_json(&server, None).unwrap_err(), INTEGRITY);
      assert_eq!(
        run(upload_snapshot(
          &server.url(),
          "user".into(),
          "secret".into(),
          false,
          true,
          unexpected_snapshot_loader(),
        ))
        .unwrap_err(),
        INTEGRITY
      );
      assert_eq!(download_json(&server, Some(&id)).unwrap(), body);
      let state = server.state.lock().unwrap();
      assert!(state.requests.iter().all(|(method, _)| method == "GET"));
      assert_eq!((state.next_revision, state.objects.len()), (revision, count));
      assert_eq!(state.objects[CURRENT_FILE].bytes, previous);
    }
  }

  /// 即使内容和摘要一致，清单与内容版本不匹配也不能拉取或覆盖。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn fractional_snapshot_rejects_mismatched_manifest_without_writes() {
    let server = FakeServer::new();
    let body = r#"{"version":1,"tables":{}}"#;
    let id = upload_json(&server, body).unwrap();
    let previous = {
      let mut state = server.state.lock().unwrap();
      let pointer = state.objects.get_mut(CURRENT_FILE).unwrap();
      let mut metadata: serde_json::Value = serde_json::from_slice(&pointer.bytes).unwrap();
      metadata["format_version"] = serde_json::json!(2);
      pointer.bytes = serde_json::to_vec(&metadata).unwrap();
      let previous = pointer.clone();
      state.requests.clear();
      previous
    };
    assert_eq!(download_json(&server, None).unwrap_err(), INTEGRITY);
    assert_eq!(
      run(upload_snapshot(
        &server.url(),
        "user".into(),
        "secret".into(),
        false,
        true,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err(),
      INTEGRITY
    );
    assert_eq!(download_json(&server, Some(&id)).unwrap(), body);
    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
    assert_eq!(state.objects[CURRENT_FILE].bytes, previous.bytes);
    assert_eq!(state.objects[CURRENT_FILE].revision, previous.revision);
  }

  /// 服务端不遵循条件写入或只提供弱 ETag 时不得修改旧指针。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn unsafe_servers_are_rejected_without_replacing_previous_pointer() {
    for weak in [false, true] {
      let server = FakeServer::new();
      upload(&server, "old").unwrap();
      let old_pointer =
        server.state.lock().unwrap().objects.get(CURRENT_FILE).unwrap().bytes.clone();
      {
        let mut state = server.state.lock().unwrap();
        state.weak_etag = weak;
        state.ignore_conditions = !weak;
      }
      assert_eq!(upload(&server, "new").unwrap_err(), UNSUPPORTED);
      assert_eq!(
        server.state.lock().unwrap().objects.get(CURRENT_FILE).unwrap().bytes,
        old_pointer
      );
    }
  }

  /// 创建快照失败或并发指针更新不得覆盖旧快照。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn failed_upload_and_conflict_preserve_previous_snapshot() {
    let server = FakeServer::new();
    let old_id = upload(&server, "old").unwrap();
    server.state.lock().unwrap().fail_snapshot_put = true;
    assert_eq!(upload(&server, "new").unwrap_err(), HTTP_ERROR);
    assert_eq!(download(&server).unwrap(), "old");
    {
      let mut state = server.state.lock().unwrap();
      state.fail_snapshot_put = false;
      state.race_pointer = true;
    }
    assert_recoverable_publish(
      &server,
      serialized_publish(&server, "new").unwrap(),
      "conflict",
      "new",
    );
    assert_eq!(download(&server).unwrap(), "old");
    assert_eq!(download_history(&server, &old_id).unwrap(), "old");
  }

  /// 验证指定 PUT 失败的对外分类，以及旧指针和历史恢复均不受影响。
  ///
  /// @since Beta v0.14.2
  fn assert_put_failure_preserves_previous(target: PutTarget, status: u16, error: &str) {
    let server = FakeServer::new();
    let old_id = upload(&server, "old").unwrap();
    let old_pointer = {
      let mut state = server.state.lock().unwrap();
      state.put_status_override = Some((target, status));
      state.objects[CURRENT_FILE].clone()
    };
    if target == PutTarget::Current {
      assert_recoverable_publish(
        &server,
        serialized_publish(&server, "new").unwrap(),
        error,
        "new",
      );
    } else {
      assert_eq!(upload(&server, "new").unwrap_err(), error, "{target:?}, HTTP {status}");
    }
    assert_eq!(download_history(&server, &old_id).unwrap(), "old");
    let state = server.state.lock().unwrap();
    assert!(state.put_status_override.is_none(), "{target:?} did not return HTTP {status}");
    assert_eq!(state.objects[CURRENT_FILE].bytes, old_pointer.bytes);
    assert_eq!(state.objects[CURRENT_FILE].revision, old_pointer.revision);
  }

  /// 最终 current PUT 仅将 412 和认证拒绝判为明确拒绝，其余失败仍须核对。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn final_current_put_distinguishes_rejection_from_unknown() {
    for (status, issue) in [
      (401, "auth"),
      (403, "auth"),
      (412, "conflict"),
      (409, "unknown"),
      (500, "unknown"),
      (503, "unknown"),
    ] {
      assert_put_failure_preserves_previous(PutTarget::Current, status, issue);
    }
  }

  /// 三次后续条件探针的认证拒绝都不是条件写入能力不受支持。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn later_probe_puts_report_auth_rejection() {
    for target in
      [PutTarget::DuplicateNoneMatch, PutTarget::StaleIfMatch, PutTarget::CorrectIfMatch]
    {
      for status in [401, 403] {
        assert_put_failure_preserves_previous(target, status, AUTH);
      }
    }
  }

  /// 临时 HTTP 错误没有提供条件写入不受支持的证据。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn later_probe_puts_report_service_unavailable_as_http_error() {
    for target in
      [PutTarget::DuplicateNoneMatch, PutTarget::StaleIfMatch, PutTarget::CorrectIfMatch]
    {
      assert_put_failure_preserves_previous(target, 503, HTTP_ERROR);
    }
  }

  /// 正常发布返回同一个可恢复的 ID，并标记已确认 current。
  /// @since Beta v0.14.2
  #[test]
  fn publish_ipc_preserves_id_on_success() {
    let server = FakeServer::new();
    let result = serialized_publish(&server, "new").unwrap();
    let id = result["snapshotId"].as_str().expect("IPC must contain a snapshot ID");
    assert!(parse_snapshot_id(id).is_some());
    assert_eq!(
      result,
      serde_json::json!({
        "snapshotId": id,
        "historicalVerified": true,
        "currentConfirmed": true,
        "currentIssue": null
      })
    );
    assert_eq!(download_history(&server, id).unwrap(), "new");
  }

  /// current 成功写入但读回失败时，历史 ID 仍须返回，且不重试 PUT。
  /// @since Beta v0.14.2
  #[test]
  fn failed_current_readback_preserves_verified_history_id() {
    let server = FakeServer::new();
    server.state.lock().unwrap().disconnect_readback = true;
    let result = serialized_publish(&server, "new").unwrap();
    assert_recoverable_publish(&server, result, "unknown", "new");
    let state = server.state.lock().unwrap();
    let writes: Vec<_> =
      state.requests.iter().filter(|(method, _)| method != "GET" && method != "PROPFIND").collect();
    assert_eq!(writes.len(), 7); // 四次探针、两次历史对象、一次 current。
    assert_eq!(writes.iter().filter(|(_, path)| path.ends_with(CURRENT_FILE)).count(), 1);
  }

  /// 确认独立清单的写入结果之前，不得变更 current。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn damaged_manifest_prevents_publish() {
    let server = FakeServer::new();
    let old_id = upload(&server, "old").unwrap();
    server.state.lock().unwrap().damage_manifest_write = true;
    assert_eq!(upload(&server, "new").unwrap_err(), INTEGRITY);
    assert_eq!(download(&server).unwrap(), "old");
    assert_eq!(download_history(&server, &old_id).unwrap(), "old");
  }

  /// 指针提交前后断线都报告未知状态，既不回滚也不删除历史快照。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn disconnect_before_or_after_publish_reports_unknown() {
    let server = FakeServer::new();
    let old_id = upload(&server, "old").unwrap();
    server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::BeforeWrite);
    let uncommitted = serialized_publish(&server, "uncommitted").unwrap();
    assert_recoverable_publish(&server, uncommitted, "unknown", "uncommitted");
    assert_eq!(download(&server).unwrap(), "old");
    server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::AfterCommit);
    let committed = serialized_publish(&server, "committed").unwrap();
    assert_recoverable_publish(&server, committed, "unknown", "committed");
    assert_eq!(download(&server).unwrap(), "committed");
    assert_eq!(download_history(&server, &old_id).unwrap(), "old");
    let state = server.state.lock().unwrap();
    assert_eq!(
      state
        .requests
        .iter()
        .filter(|(method, path)| method == "PUT" && path.ends_with(CURRENT_FILE))
        .count(),
      3
    );
  }

  /// 断线留下半个 current 时，新旧两个 ID 仍能恢复且不尝试修复指针。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn truncated_current_after_disconnect_is_recoverable_by_old_id() {
    let server = FakeServer::new();
    let old_id = upload(&server, "old").unwrap();
    server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::AfterTruncate);
    let interrupted = serialized_publish(&server, "interrupted").unwrap();
    assert_recoverable_publish(&server, interrupted, "unknown", "interrupted");
    let error = download(&server).unwrap_err();
    assert_eq!(error, INVALID_METADATA);
    assert!(error.contains("之前的快照 ID"));
    assert_eq!(upload(&server, "replacement").unwrap_err(), INVALID_METADATA);
    let (truncated, request_count) = {
      let state = server.state.lock().unwrap();
      (state.objects[CURRENT_FILE].bytes.clone(), state.request_count)
    };
    assert_eq!(download_history(&server, &old_id).unwrap(), "old");
    let state = server.state.lock().unwrap();
    assert_eq!(state.request_count, request_count + 2);
    assert_eq!(state.objects[CURRENT_FILE].bytes, truncated);
  }

  /// 快照被破坏或信封试图引用其他路径时绝不返回数据。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn corrupted_snapshot_and_untrusted_metadata_are_rejected() {
    let server = FakeServer::new();
    let id = upload(&server, "original").unwrap();
    let name = format!("teyvatguide-sync-{id}.json");
    server.state.lock().unwrap().objects.get_mut(&name).unwrap().bytes =
      transport_fixture("tampered").into_bytes();
    // 数据同长度但哈希不匹配；current 与历史下载都必须拒绝。
    assert_eq!(download(&server).unwrap_err(), INTEGRITY);
    assert_eq!(download_history(&server, &id).unwrap_err(), INTEGRITY);
    assert_eq!(upload(&server, "replacement").unwrap_err(), INTEGRITY);
    {
      let mut state = server.state.lock().unwrap();
      let pointer = &mut state.objects.get_mut(CURRENT_FILE).unwrap().bytes;
      let mut value: serde_json::Value = serde_json::from_slice(pointer).unwrap();
      value["snapshot_file"] = serde_json::Value::String("../other.json".into());
      *pointer = serde_json::to_vec(&value).unwrap();
    }
    assert_eq!(download(&server).unwrap_err(), INVALID_METADATA);
  }

  /// 版本只接受对象中唯一的正整数；未知版本不能掩盖损坏的 JSON。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn malformed_manifest_versions_are_invalid_metadata() {
    for body in [
      "{}",
      "[2]",
      r#"{"format_version":0}"#,
      r#"{"format_version":-2}"#,
      r#"{"format_version":2.0}"#,
      r#"{"format_version":2e0}"#,
      r#"{"format_version":"2"}"#,
      r#"{"format_version":true}"#,
      r#"{"format_version":null}"#,
      r#"{"format_version":1,"format_version":2}"#,
      r#"{"format_version":2,"format\u005fversion":2}"#,
      r#"{"format_version":2,"future":[}"#,
      r#"{"format_version":2} {}"#,
    ] {
      assert_eq!(parse_metadata(body.as_bytes(), None).err(), Some(INVALID_METADATA), "{body}");
    }
    let invalid_utf8 = b"{\"format_version\":2,\"future\":\"\xff\"}";
    assert_eq!(parse_metadata(invalid_utf8, None).err(), Some(INVALID_METADATA));
    let future = br#"{"format_version":4294967296,"future":{"value":true}}"#;
    assert_eq!(parse_metadata(future, None).err(), Some(VERSION_UNSUPPORTED));
  }

  /// 旧信封的字节格式保持不变；未知 current 不触发导出或写入，且旧历史仍可读取。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn future_current_blocks_publish_without_touching_v1_history() {
    let server = FakeServer::new();
    let old_snapshot = "old";
    let old_id = upload(&server, old_snapshot).unwrap();
    assert_eq!(download(&server).unwrap(), old_snapshot);
    let manifest = format!("teyvatguide-sync-{old_id}.manifest.json");
    let snapshot = format!("teyvatguide-sync-{old_id}.json");
    let old_payload = transport_fixture(old_snapshot);
    let legacy_pointer = format!(
      r#"{{"format_version":1,"snapshot_id":"{old_id}","snapshot_file":"{snapshot}","byte_length":{},"sha256":"{}"}}"#,
      old_payload.len(),
      digest(old_payload.as_bytes())
    );
    let future_pointer = br#"{"format_version":4,"future":{"private-response":"do-not-follow"}}"#;
    let (revision, object_count) = {
      let mut state = server.state.lock().unwrap();
      assert_eq!(state.objects[CURRENT_FILE].bytes, legacy_pointer.as_bytes());
      assert_eq!(state.objects[&manifest].bytes, legacy_pointer.as_bytes());
      state.objects.get_mut(CURRENT_FILE).unwrap().bytes = future_pointer.to_vec();
      state.requests.clear();
      (state.next_revision, state.objects.len())
    };

    let error = run(upload_snapshot(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      unexpected_snapshot_loader(),
    ))
    .unwrap_err();
    assert_eq!(error, VERSION_UNSUPPORTED);
    assert_eq!(download(&server).unwrap_err(), VERSION_UNSUPPORTED);
    assert_eq!(download_history(&server, &old_id).unwrap(), old_snapshot);

    let state = server.state.lock().unwrap();
    assert_eq!(
      state.requests,
      [
        ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
        ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
        ("GET".to_string(), format!("/dav/{manifest}")),
        ("GET".to_string(), format!("/dav/{snapshot}")),
      ]
    );
    assert_eq!((state.next_revision, state.objects.len()), (revision, object_count));
    assert_eq!(state.objects[CURRENT_FILE].bytes, future_pointer.as_slice());
    assert_eq!(state.objects[&manifest].bytes, legacy_pointer.as_bytes());
  }

  /// 历史清单 404 时只可改读同 ID 的 current，仍需校验数据且全程只读。
  /// @since Beta v0.14.2
  #[test]
  fn missing_history_only_falls_back_to_a_verified_matching_current() {
    let server = FakeServer::new();
    let id = upload(&server, "old").unwrap();
    let other_id = Uuid::new_v4().to_string();
    let manifest = format!("teyvatguide-sync-{id}.manifest.json");
    let snapshot = format!("teyvatguide-sync-{id}.json");
    let before_revision = {
      let mut state = server.state.lock().unwrap();
      state.objects.remove(&manifest).unwrap();
      state.requests.clear();
      state.next_revision
    };
    assert_eq!(download_history(&server, &id).unwrap(), "old");
    assert_eq!(download_history(&server, &other_id).unwrap_err(), HISTORY_NOT_FOUND);
    {
      let mut state = server.state.lock().unwrap();
      state.objects.get_mut(&snapshot).unwrap().bytes = transport_fixture("bad").into_bytes();
    }
    assert_eq!(download_history(&server, &id).unwrap_err(), INTEGRITY);
    server.state.lock().unwrap().objects.remove(CURRENT_FILE).unwrap();
    assert_eq!(download_history(&server, &id).unwrap_err(), HISTORY_NOT_FOUND);
    let state = server.state.lock().unwrap();
    let get_paths: Vec<_> = state
      .requests
      .iter()
      .map(|(method, path)| {
        assert_eq!(method, "GET");
        path.strip_prefix("/dav/").unwrap()
      })
      .collect();
    assert_eq!(
      get_paths,
      [
        &manifest,
        CURRENT_FILE,
        &snapshot,
        &format!("teyvatguide-sync-{other_id}.manifest.json"),
        CURRENT_FILE,
        &manifest,
        CURRENT_FILE,
        &snapshot,
        &manifest,
        CURRENT_FILE,
      ]
    );
    assert_eq!(state.next_revision, before_revision);
  }

  /// 非 404 的历史 GET 错误不触发 fallback，也不会误报协议不兼容。
  /// @since Beta v0.14.2
  #[test]
  fn history_http_errors_do_not_fall_back_or_write() {
    let server = FakeServer::new();
    let id = upload(&server, "current").unwrap();
    let manifest = format!("teyvatguide-sync-{id}.manifest.json");
    for status in [410, 503] {
      {
        let mut state = server.state.lock().unwrap();
        state.get_status_override = Some((manifest.clone(), status));
        state.requests.clear();
      }
      assert_eq!(download_history(&server, &id).unwrap_err(), HTTP_ERROR);
      let state = server.state.lock().unwrap();
      assert_eq!(state.requests, [("GET".into(), format!("/dav/{manifest}"))]);
    }
    let error = run(upload_snapshot(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      unexpected_snapshot_loader(),
    ))
    .unwrap_err();
    assert_eq!(error, HTTP_ERROR);
    assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method == "GET"));
  }

  /// 核对只读取，比较正好匹配的 current、独立清单和快照内容，不返回任何记录。
  /// @since Beta v0.14.2
  #[test]
  fn check_publish_only_confirms_fully_verified_matching_current() {
    let server = FakeServer::new();
    let before = upload(&server, "old").unwrap();
    server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::AfterCommit);
    let published = serialized_publish(&server, "new").unwrap();
    let id = published["snapshotId"].as_str().unwrap();
    assert_eq!(published["currentIssue"], "unknown");
    let revision = {
      let mut state = server.state.lock().unwrap();
      state.requests.clear();
      state.next_revision
    };
    let check = |id: &str, unsafe_http| {
      run(check_publish(
        &server.url(),
        "user".into(),
        "secret".into(),
        false,
        unsafe_http,
        id.to_owned(),
      ))
      .map(|status| serde_json::to_value(status).unwrap())
    };
    assert_eq!(check(id, false).unwrap_err(), INSECURE_HTTP);
    assert_eq!(check("bad-id", true).unwrap_err(), INVALID_SNAPSHOT_ID);
    assert!(server.state.lock().unwrap().requests.is_empty());
    assert_eq!(check(&before, true).unwrap(), serde_json::json!({"currentConfirmed": false}));
    assert_eq!(check(id, true).unwrap(), serde_json::json!({"currentConfirmed": true}));

    let (payload, manifest) = {
      let mut state = server.state.lock().unwrap();
      let payload = state.objects.get_mut(&format!("teyvatguide-sync-{id}.json")).unwrap();
      let saved = std::mem::replace(&mut payload.bytes, transport_fixture("bad").into_bytes());
      (saved, format!("teyvatguide-sync-{id}.manifest.json"))
    };
    assert_eq!(check(id, true).unwrap_err(), INTEGRITY);
    {
      let mut state = server.state.lock().unwrap();
      state.objects.get_mut(&format!("teyvatguide-sync-{id}.json")).unwrap().bytes = payload;
      state.objects.remove(&manifest).unwrap();
    }
    assert_eq!(check(id, true).unwrap_err(), HISTORY_UNSAFE);
    let mut state = server.state.lock().unwrap();
    state.objects.remove(CURRENT_FILE).unwrap();
    drop(state);
    assert_eq!(check(id, true).unwrap(), serde_json::json!({"currentConfirmed": false}));
    let state = server.state.lock().unwrap();
    assert_eq!(state.next_revision, revision);
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
  }

  /// 历史 ID 须为规范 UUID，清单须绑定请求 ID，并通过版本、长度与摘要格式校验。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn invalid_history_ids_and_manifests_are_rejected() {
    let server = FakeServer::new();
    for invalid in ["../current.json", "%2f", "00000000-0000-4000-0000-000000000000"] {
      assert_eq!(download_history(&server, invalid).unwrap_err(), INVALID_SNAPSHOT_ID);
    }
    assert_eq!(server.state.lock().unwrap().request_count, 0);
    let absent = Uuid::new_v4().to_string();
    assert_eq!(download_history(&server, &absent).unwrap_err(), HISTORY_NOT_FOUND);
    let id = upload(&server, "original").unwrap();
    let name = format!("teyvatguide-sync-{id}.manifest.json");
    let original: serde_json::Value =
      serde_json::from_slice(&server.state.lock().unwrap().objects[&name].bytes).unwrap();
    for (field, replacement, error) in [
      ("format_version", serde_json::json!(4), VERSION_UNSUPPORTED),
      ("format_version", serde_json::json!(3), INTEGRITY),
      ("future_field", serde_json::json!(true), INVALID_METADATA),
      ("byte_length", serde_json::json!(MAX_SNAPSHOT_BYTES + 1), INVALID_METADATA),
      ("sha256", serde_json::json!("g".repeat(64)), INVALID_METADATA),
      ("snapshot_file", serde_json::json!("../other.json"), INVALID_METADATA),
    ] {
      let mut metadata = original.clone();
      metadata[field] = replacement;
      server.state.lock().unwrap().objects.get_mut(&name).unwrap().bytes =
        serde_json::to_vec(&metadata).unwrap();
      assert_eq!(download_history(&server, &id).unwrap_err(), error);
    }
    // 恢复原清单才能换发 current；另一份完全有效的清单仍不能回答此 ID 的请求。
    server.state.lock().unwrap().objects.get_mut(&name).unwrap().bytes =
      serde_json::to_vec(&original).unwrap();
    let other = upload(&server, "other").unwrap();
    {
      let mut state = server.state.lock().unwrap();
      let wrong_manifest =
        state.objects[&format!("teyvatguide-sync-{other}.manifest.json")].bytes.clone();
      state.objects.get_mut(&name).unwrap().bytes = wrong_manifest;
    }
    assert_eq!(download_history(&server, &id).unwrap_err(), INVALID_METADATA);
    assert_eq!(download(&server).unwrap(), "other");
  }

  /// 认证和重定向时只返回脱敏错误，且不跟随跳转。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn errors_are_redacted_and_redirects_are_not_followed() {
    let server = FakeServer::new();
    server.state.lock().unwrap().status_override = Some(401);
    let error = download(&server).unwrap_err();
    assert_eq!(error, AUTH);
    for secret in ["user", "secret", "private-response", &server.url()] {
      assert!(!error.contains(secret));
    }
    {
      let mut state = server.state.lock().unwrap();
      state.status_override = Some(302);
      state.request_count = 0;
    }
    assert_eq!(download(&server).unwrap_err(), REDIRECT);
    assert_eq!(server.state.lock().unwrap().request_count, 1);
  }

  /// 即使响应不声明 Content-Length，也要按实际流量检查上限。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn response_limits_cover_declared_close_delimited_and_chunked_bodies() {
    let server = FakeServer::new();
    upload(&server, "original").unwrap();
    for framing in [ResponseFraming::CloseDelimited, ResponseFraming::Chunked] {
      server.state.lock().unwrap().current_framing = framing;
      assert_eq!(download(&server).unwrap(), "original");
    }
    server.state.lock().unwrap().objects.get_mut(CURRENT_FILE).unwrap().bytes =
      vec![b'x'; MAX_METADATA_BYTES + 1];
    for framing in
      [ResponseFraming::ContentLength, ResponseFraming::CloseDelimited, ResponseFraming::Chunked]
    {
      server.state.lock().unwrap().current_framing = framing;
      assert_eq!(download(&server).unwrap_err(), RESPONSE_TOO_LARGE);
    }
  }

  /// 本地连接参数不合法时，既不发送请求也不轮询导出。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn invalid_upload_connection_does_not_poll_snapshot_loader() {
    let server = FakeServer::new();
    let http_address = server.url();
    for (address, error) in [("invalid-url", INVALID_URL), (http_address.as_str(), INSECURE_HTTP)] {
      assert_eq!(
        run(upload_snapshot(
          address,
          "user".into(),
          "secret".into(),
          false,
          false,
          unexpected_snapshot_loader(),
        ))
        .unwrap_err(),
        error
      );
    }
    assert_eq!(server.state.lock().unwrap().request_count, 0);
  }

  /// current 读取失败时不检查目录也不轮询导出，并且只返回脱敏错误。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn current_request_failure_does_not_poll_snapshot_loader() {
    for (status, expected) in [(None, NETWORK), (Some(401), AUTH), (Some(403), AUTH)] {
      let server = FakeServer::new();
      {
        let mut state = server.state.lock().unwrap();
        state.status_override = status;
        state.disconnect_current_get = status.is_none();
      }
      let error = run(upload_snapshot(
        &server.url(),
        "user".into(),
        "secret".into(),
        false,
        true,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err();
      assert_eq!(error, expected);
      let state = server.state.lock().unwrap();
      assert_eq!(state.requests, [("GET".to_string(), format!("/dav/{CURRENT_FILE}"))]);
      assert!(state.objects.is_empty());
    }
  }

  /// 目录探测错误不得触发导出或写入，不把响应体、地址或凭证带入错误。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn directory_probe_failure_does_not_poll_snapshot_loader() {
    for (status, expected) in [
      (404, DIRECTORY_NOT_FOUND),
      (410, DIRECTORY_NOT_FOUND),
      (401, AUTH),
      (403, AUTH),
      (302, REDIRECT),
      (500, HTTP_ERROR),
    ] {
      let server = FakeServer::new();
      server.state.lock().unwrap().directory_status = Some(status);
      let address = format!("http://{}/dav", server.address);
      let error = run(upload_snapshot(
        &address,
        "user".into(),
        "secret".into(),
        false,
        true,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err();
      assert_eq!(error, expected);
      for private in [address.as_str(), "user", "secret", "private-response"] {
        assert!(!error.contains(private));
      }
      let state = server.state.lock().unwrap();
      assert_eq!(
        state.requests,
        [
          ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
          ("PROPFIND".to_string(), "/dav/".to_string()),
        ]
      );
      assert!(state.saw_authenticated_directory_probe);
      assert!(state.objects.is_empty());
    }
  }

  /// 首次发布允许 207 和明确未实现的状态，但不在导出成功前执行写入探针。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn first_publish_loader_failure_leaves_remote_untouched() {
    const EXPORT_ERROR: &str = "SYNC_INVALID：合成导出错误";
    for status in [207, 405, 501] {
      let server = FakeServer::new();
      server.state.lock().unwrap().directory_status = Some(status);
      let error =
        run(upload_snapshot(&server.url(), "user".into(), "secret".into(), false, true, async {
          assert_eq!(server.state.lock().unwrap().request_count, 2);
          Err(EXPORT_ERROR.to_string())
        }))
        .unwrap_err();
      assert_eq!(error, EXPORT_ERROR);
      let state = server.state.lock().unwrap();
      assert_eq!(
        state.requests,
        [
          ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
          ("PROPFIND".to_string(), "/dav/".to_string()),
        ]
      );
      assert!(state.saw_authenticated_directory_probe);
      assert!(state.objects.is_empty());
    }
  }

  /// 独立清单不可用时保留仍可读取的 current，不导出、不写入。
  /// @since Beta v0.14.2
  #[test]
  fn preflight_protects_current_when_its_history_is_missing_or_unusable() {
    for damage in ["missing", "malformed", "mismatch", "oversized"] {
      let server = FakeServer::new();
      let id = upload(&server, "only current is usable").unwrap();
      let manifest = format!("teyvatguide-sync-{id}.manifest.json");
      let (pointer, revision, object_count) = {
        let mut state = server.state.lock().unwrap();
        let mut history = state.objects.remove(&manifest).unwrap();
        let replacement = match damage {
          "missing" => None,
          "malformed" => Some(b"{".to_vec()),
          "mismatch" => {
            let mut metadata: serde_json::Value = serde_json::from_slice(&history.bytes).unwrap();
            metadata["sha256"] = serde_json::json!("0".repeat(64));
            Some(serde_json::to_vec(&metadata).unwrap())
          }
          "oversized" => Some(vec![b'x'; MAX_METADATA_BYTES + 1]),
          _ => unreachable!(),
        };
        if let Some(replacement) = replacement {
          history.bytes = replacement;
          state.objects.insert(manifest, history);
        }
        state.requests.clear();
        (state.objects[CURRENT_FILE].bytes.clone(), state.next_revision, state.objects.len())
      };
      assert_eq!(download(&server).unwrap(), "only current is usable");
      let error = run(upload_snapshot(
        &server.url(),
        "user".into(),
        "secret".into(),
        false,
        true,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err();
      assert!(error.starts_with("WEBDAV_HISTORY_UNSAFE："), "{damage}: {error}");
      let state = server.state.lock().unwrap();
      assert_eq!(state.objects[CURRENT_FILE].bytes, pointer);
      assert_eq!((state.next_revision, state.objects.len()), (revision, object_count));
      assert!(state.requests.iter().all(|(method, _)| method == "GET"));
    }
  }

  /// 已有 current 只预检一次，发布必须使用导出前读到的 ETag。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn existing_current_uses_etag_from_before_snapshot_loader() {
    let server = FakeServer::new();
    let old_id = upload(&server, "old").unwrap();
    server.state.lock().unwrap().requests.clear();
    let current_path = format!("/dav/{CURRENT_FILE}");
    let snapshot_path = format!("/dav/teyvatguide-sync-{old_id}.json");
    let manifest_path = format!("/dav/teyvatguide-sync-{old_id}.manifest.json");
    let address = server.url();
    let result =
      run(upload_snapshot(&address, "user".into(), "secret".into(), false, true, async {
        let mut state = server.state.lock().unwrap();
        assert_eq!(
          state.requests,
          [
            ("GET".to_string(), current_path.clone()),
            ("GET".to_string(), snapshot_path),
            ("GET".to_string(), manifest_path),
          ]
        );
        state.next_revision += 1;
        let revision = state.next_revision;
        state.objects.get_mut(CURRENT_FILE).unwrap().revision = revision;
        Ok(transport_fixture("new"))
      }));
    assert_recoverable_publish(
      &server,
      serde_json::to_value(result.unwrap()).unwrap(),
      "conflict",
      "new",
    );
    let state = server.state.lock().unwrap();
    assert_eq!(
      state
        .requests
        .iter()
        .filter(|(method, path)| method == "GET" && path == &current_path)
        .count(),
      1
    );
    assert!(!state.requests.iter().any(|(method, _)| method == "PROPFIND"));
  }

  /// 输入超过上限时在只读预检之后、任何写入之前失败，不截断数据。
  ///
  /// @since Beta v0.14.2
  #[test]
  fn snapshot_size_limit_is_enforced_before_writes() {
    let server = FakeServer::new();
    let too_large = "x".repeat(MAX_SNAPSHOT_BYTES + 1);
    assert_eq!(upload_json(&server, &too_large).unwrap_err(), TOO_LARGE);
    let state = server.state.lock().unwrap();
    assert_eq!(state.request_count, 2);
    assert!(state.objects.is_empty());
  }
}
