//! WebDAV HTTP 客户端、请求构造和受限响应读取。
//! @since Beta v0.14.2

use super::directory::DirectoryListingError;
use super::listing::{DirectoryListing, parse_directory_listing, validate_raw_href_segments};
use super::{
  AUTH, CLIENT_ERROR, DIRECTORY_NOT_FOUND, HTTP_ERROR, INSECURE_HTTP, INVALID_CREDENTIALS,
  INVALID_METADATA, INVALID_URL, MAX_DIRECTORY_RESPONSE_BYTES, MAX_METADATA_BYTES, NETWORK,
  OBJECT_EXISTS, REDIRECT, REQUEST_TIMEOUT, RESPONSE_TOO_LARGE, SyncResult, TIMEOUT, UNSUPPORTED,
};
use chrono::{DateTime, SecondsFormat, Utc};
use reqwest::{
  Client, Method, Response, StatusCode,
  header::{
    ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_TYPE, ETAG, HeaderMap, HeaderName, HeaderValue,
    IF_NONE_MATCH, LAST_MODIFIED,
  },
  redirect::Policy,
};
use std::time::Duration;
use tokio::time::{sleep, timeout};
use url::Url;
use zeroize::Zeroizing;

/// 已限制长度的 HTTP 响应及其强 ETag 候选值。
///
/// @since Beta v0.14.2
pub(super) struct Resource {
  pub(super) bytes: Vec<u8>,
  pub(super) etag: Option<HeaderValue>,
  weak_etag: bool,
  pub(super) last_modified: Option<String>,
}

/// 仅在一次操作期间持有连接信息和认证凭证。
///
/// @since Beta v0.14.2
pub(super) struct Webdav {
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
pub(super) fn create_webdav(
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
  pub(super) async fn check_directory(&self) -> SyncResult<()> {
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
  pub(super) async fn list_depth(
    &self,
    include_children: bool,
  ) -> Result<DirectoryListing, DirectoryListingError> {
    let method = Method::from_bytes(b"PROPFIND").map_err(|_| DirectoryListingError::Invalid)?;
    let response = self
      .request(method, "")
      .map_err(DirectoryListingError::Fixed)?
      .header("depth", if include_children { "1" } else { "0" })
      .header(CONTENT_TYPE, "application/xml; charset=utf-8")
      .body(r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getlastmodified/></d:prop></d:propfind>"#)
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
      StatusCode::FORBIDDEN if include_children => Err(DirectoryListingError::ChildrenForbidden),
      StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(DirectoryListingError::Fixed(AUTH)),
      status if status.is_redirection() => Err(DirectoryListingError::Fixed(REDIRECT)),
      _ => Err(DirectoryListingError::Fixed(status_error(status))),
    }
  }

  /// 读取并严格解析目标目录及其直接子项；该请求只读且不会跟随服务器 href。
  /// @since Beta v0.14.2
  pub(super) async fn list_depth_one(&self) -> Result<DirectoryListing, DirectoryListingError> {
    self.list_depth(true).await
  }

  /// 用 GET 单独检查标准同步文件，不下载正文。只有明确的 404 表示文件不存在。
  /// @since Beta v0.14.2
  pub(super) async fn file_exists(&self, filename: &str) -> SyncResult<bool> {
    let response = self.request(Method::GET, filename)?.send().await.map_err(network_error)?;
    match response.status() {
      StatusCode::NOT_FOUND => Ok(false),
      StatusCode::OK => Ok(true),
      status => Err(status_error(status)),
    }
  }

  /// 读取一个文件；404 与其他错误明确区分，响应大小受到限制。
  ///
  /// @since Beta v0.14.2
  pub(super) async fn get(&self, filename: &str, limit: usize) -> SyncResult<Option<Resource>> {
    let response = self.request(Method::GET, filename)?.send().await.map_err(network_error)?;
    if response.status() == StatusCode::NOT_FOUND {
      return Ok(None);
    }
    if response.status() != StatusCode::OK {
      return Err(status_error(response.status()));
    }
    let etag = strong_etag(response.headers());
    let weak_etag = etag.is_none() && weak_etag(response.headers()).is_some();
    let last_modified = normalized_last_modified(response.headers());
    let bytes = read_limited(response, limit).await?;
    Ok(Some(Resource { bytes, etag, weak_etag, last_modified }))
  }

  /// Apache 刚写完文件时可能短暂返回弱 ETag。仅重读相同内容，绝不重发 PUT。
  /// @since Beta v0.14.2
  pub(super) async fn get_for_publish(&self, filename: &str) -> SyncResult<Option<Resource>> {
    self.get_metadata(filename, false).await
  }

  /// 扫描时只在额外重读超时后保留首次响应，仍需校验快照且不能用弱标签上传。
  /// @since Beta v0.14.2
  pub(super) async fn get_for_scan(&self, filename: &str) -> SyncResult<Option<Resource>> {
    self.get_metadata(filename, true).await
  }

  /// 初次读取错误及重读时确认的内容变化必须返回给调用方。
  /// @since Beta v0.14.2
  async fn get_metadata(
    &self,
    filename: &str,
    allow_weak_on_timeout: bool,
  ) -> SyncResult<Option<Resource>> {
    let Some(first) = self.get(filename, MAX_METADATA_BYTES).await? else {
      return Ok(None);
    };
    if !first.weak_etag {
      return Ok(Some(first));
    }
    // 只限制额外请求耗时，不缩短正常 GET 的请求上限或延长外层操作期限。
    let reread = timeout(Duration::from_secs(5), async {
      for delay in [300, 500, 800] {
        sleep(Duration::from_millis(delay)).await;
        let next = self.get(filename, MAX_METADATA_BYTES).await?.ok_or(UNSUPPORTED)?;
        if next.bytes != first.bytes {
          return Err(UNSUPPORTED);
        }
        if !next.weak_etag {
          return Ok(Some(next));
        }
      }
      Ok(None)
    })
    .await
    .unwrap_or(Err(TIMEOUT));
    match reread {
      Ok(None) => Ok(Some(first)),
      Err(TIMEOUT) if allow_weak_on_timeout => Ok(Some(first)),
      other => other,
    }
  }

  /// 仅请求创建 UUID 对象；冲突时不重试，也不降级为无条件写入。
  ///
  /// @since Beta v0.14.2
  pub(super) async fn put_new(&self, filename: &str, body: Vec<u8>) -> SyncResult<()> {
    let status = self.put(filename, body, (IF_NONE_MATCH, HeaderValue::from_static("*"))).await?;
    if put_succeeded(status) {
      Ok(())
    } else if status == StatusCode::PRECONDITION_FAILED {
      Err(OBJECT_EXISTS)
    } else {
      Err(status_error(status))
    }
  }

  /// 无条件写入新生成的 UUID 快照或独立清单，拒绝 current、探针及其他文件名。
  ///
  /// @since Beta v0.14.2
  pub(super) async fn put_unique(&self, filename: &str, body: Vec<u8>) -> SyncResult<()> {
    unique_filename_id(filename).ok_or(INVALID_METADATA)?;
    let response = self
      .request(Method::PUT, filename)?
      .header(CONTENT_TYPE, "application/json")
      .body(body)
      .send()
      .await
      .map_err(network_error)?;
    if put_succeeded(response.status()) { Ok(()) } else { Err(status_error(response.status())) }
  }

  /// 使用指定条件发送 PUT；只读取状态，丢弃服务端响应体。
  /// 调用方根据阶段解释请求失败是否意味着发布结果未知。
  ///
  /// @since Beta v0.14.2
  pub(super) async fn put(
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
  normalize_modified_time(headers.get(LAST_MODIFIED)?.to_str().ok()?)
}

/// 将目录属性和 HTTP 响应时间统一为可排序的 UTC 秒级时间。
/// @since Beta v0.14.2
pub(super) fn normalize_modified_time(value: &str) -> Option<String> {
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
pub(super) fn strong_etag(headers: &HeaderMap) -> Option<HeaderValue> {
  parse_etag(headers, false)
}

/// 仅识别单个、语法合法的弱 ETag；其值绝不作为条件写入的强 ETag 使用。
///
/// @since Beta v0.14.2
fn weak_etag(headers: &HeaderMap) -> Option<HeaderValue> {
  parse_etag(headers, true)
}

/// 解析单个强或弱 ETag，复用相同的实体标签字符校验。
///
/// @since Beta v0.14.2
fn parse_etag(headers: &HeaderMap, weak: bool) -> Option<HeaderValue> {
  let mut values = headers.get_all(ETAG).iter();
  let value = values.next()?;
  if values.next().is_some() {
    return None;
  }
  let bytes = value.as_bytes();
  let prefix = if weak { b"W/\"".as_slice() } else { b"\"".as_slice() };
  if bytes.len() <= prefix.len() || !bytes.starts_with(prefix) || bytes[bytes.len() - 1] != b'"' {
    return None;
  }
  if !bytes[prefix.len()..bytes.len() - 1]
    .iter()
    .all(|byte| *byte == 0x21 || (0x23..=0x7e).contains(byte) || *byte >= 0x80)
  {
    return None;
  }
  Some(value.clone())
}

/// 只接受精确的 UUIDv4 数据文件或独立清单文件名。
///
/// @since Beta v0.14.2
pub(super) fn unique_filename_id(filename: &str) -> Option<uuid::Uuid> {
  let suffix = filename.strip_prefix("teyvatguide-sync-")?;
  let id = suffix.strip_suffix(".manifest.json").or_else(|| suffix.strip_suffix(".json"))?;
  super::snapshot::parse_snapshot_id(id)
}

/// 判断 PUT 成功状态，拒绝其他状态和所有重定向。
///
/// @since Beta v0.14.2
pub(super) fn put_succeeded(status: StatusCode) -> bool {
  matches!(status, StatusCode::OK | StatusCode::CREATED | StatusCode::NO_CONTENT)
}

/// 仅当写入结果与预期的条件行为矛盾时报告不兼容；其余 HTTP 错误保留原分类。
/// @since Beta v0.14.2
pub(super) fn probe_put_error(status: StatusCode) -> &'static str {
  if put_succeeded(status) || status == StatusCode::PRECONDITION_FAILED {
    UNSUPPORTED
  } else {
    status_error(status)
  }
}

#[cfg(test)]
#[path = "../../../tests/record_sync/weak_etag.rs"]
mod weak_etag_tests;
