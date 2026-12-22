//! 胡桃云桌面授权。凭据由前端的胡桃账号 Store 统一管理。
//! @since Beta v0.14.4

pub(crate) mod login;
pub(crate) use login::handle_callback;

use reqwest::{Client, Response, StatusCode, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;
use tauri::WebviewWindow;
use zeroize::Zeroizing;

const API: &str = "https://homa.snapgenshin.cn/api/desktop-auth";
const CLIENT_ID: &str = "bb01793b-96b1-41e1-b665-0fe282aa91dc";
const SCOPE: &str = "identity profile gacha.read gacha.upload";
const DELETE_SCOPE: &str = "gacha.delete";
const REAUTH: &str = "HUTAO_REAUTH:胡桃云授权已失效，请重新登录";
const NETWORK: &str = "无法连接胡桃云，请检查网络后重试";
const REFRESH_RETRY: &str = "HUTAO_REFRESH_RETRY:无法连接胡桃云，请检查网络后重试";
const INVALID: &str = "胡桃云响应格式异常";

/// 仅保留当前浏览器登录的回调等待项。
/// @since Beta v0.14.2
#[derive(Default)]
pub(crate) struct DesktopAuth {
  pending: std::sync::Mutex<Option<login::Pending>>,
}

/// 返回登录令牌和当前授权的删除能力，交由同一个 Store 写入会话。
/// @since Beta v0.14.2
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct LoginRes {
  access_token: String,
  refresh_token: String,
  expires_in: u64,
  can_delete: bool,
}

/// 授权码与刷新令牌交换使用相同的响应格式。
/// @since Beta v0.14.2
#[derive(Deserialize)]
struct Tokens {
  access_token: String,
  refresh_token: String,
  token_type: String,
  scope: String,
  expires_in: u64,
}

/// 仅接受已获批的资源操作，调用方无法指定请求地址、方法或认证头。
/// @since Beta v0.14.2
#[derive(Deserialize)]
#[serde(
  tag = "action",
  rename_all = "camelCase",
  rename_all_fields = "camelCase",
  deny_unknown_fields
)]
pub(crate) enum Resource {
  Me,
  Profile,
  Entries,
  UploadStatus,
  Records { uid: String, before_id: Option<String> },
  Upload { data: Value },
  Delete { uid: String },
}

/// 限制凭据与祈愿数据的调用方。
/// @since Beta v0.14.2
fn check_window(window: &WebviewWindow) -> Result<(), &'static str> {
  if window.label() != "TeyvatGuide" || !cfg!(any(windows, target_os = "macos")) {
    return Err("胡桃云授权仅支持 Windows 和 macOS 主窗口");
  }
  Ok(())
}

/// 独立的 HTTPS 客户端，禁止重定向和底层自动重放单次凭据。
/// @since Beta v0.14.2
fn client(use_proxy: bool) -> Result<Client, &'static str> {
  let mut builder = Client::builder()
    .https_only(true)
    .redirect(Policy::none())
    .retry(reqwest::retry::never())
    .timeout(Duration::from_secs(30));
  if !use_proxy {
    builder = builder.no_proxy();
  }
  builder.build().map_err(|_| NETWORK)
}

/// 读取服务端要求的等待秒数。
/// @since Beta v0.14.2
fn retry_seconds(response: &Response) -> u32 {
  response
    .headers()
    .get("Retry-After")
    .and_then(|v| v.to_str().ok())
    .and_then(|v| v.parse().ok())
    .unwrap_or(60)
}

/// 将服务端错误映射为固定文案，避免转发响应正文。
/// @since Beta v0.14.2
async fn resource_error(response: Response) -> String {
  let status = response.status();
  let seconds = retry_seconds(&response);
  let payload = response.json::<Value>().await.unwrap_or_default();
  match payload.get("error").and_then(Value::as_str) {
    Some("insufficient_scope") => "胡桃云授权权限不足，请重新授权".into(),
    Some("gacha_upload_unavailable") => "当前胡桃通行证没有祈愿上传权益".into(),
    Some("gacha_delete_unavailable") => "当前胡桃通行证没有祈愿删除权益".into(),
    Some("uid_limit") => "胡桃云祈愿备份 UID 数量已达上限".into(),
    Some("invalid_records") => "祈愿记录格式无效，请检查后重试".into(),
    _ => match status.as_u16() {
      404 => "未找到该 UID 的胡桃云备份".into(),
      429 => format!("胡桃云请求过于频繁，请在 {seconds} 秒后重试"),
      503 => "胡桃云暂时不可用，请稍后重试".into(),
      code => format!("胡桃云请求失败（{code}）"),
    },
  }
}

/// 单次凭据仅在请求尚未发出或明确收到 slow_down 时允许恢复。
/// @since Beta v0.14.4
/// @param client - 用于换取令牌的 HTTPS 客户端
/// @param fields - OAuth 表单字段
/// @param require_delete - 是否要求令牌包含删除祈愿记录权限
async fn exchange(
  client: &Client,
  fields: &[(&str, &str)],
  require_delete: bool,
) -> Result<LoginRes, String> {
  let refresh = fields.iter().find(|(key, _)| *key == "refresh_token").map(|(_, v)| *v);
  let body = url::form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish();
  let failure = if refresh.is_some() { REAUTH } else { "胡桃云换码失败，请重新登录" };
  let response = client
    .post(format!("{API}/token"))
    .header("Content-Type", "application/x-www-form-urlencoded")
    .body(body)
    .send()
    .await
    .map_err(|error| {
      if refresh.is_some() && (error.is_connect() || error.is_builder()) {
        REFRESH_RETRY
      } else {
        failure
      }
    })?;
  if !response.status().is_success() {
    let seconds = retry_seconds(&response);
    if response.status() == StatusCode::TOO_MANY_REQUESTS
      && response.headers().get("Content-Type").and_then(|v| v.to_str().ok()).is_some_and(|v| {
        v.split(';').next().is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
      })
      && response.json::<Value>().await.ok().is_some_and(|v| v["error"] == "slow_down")
    {
      return Err(format!("HUTAO_RETRY:{seconds}"));
    }
    return Err(failure.into());
  }
  let tokens = response.json::<Tokens>().await.map_err(|_| failure)?;
  let mut access = Zeroizing::new(tokens.access_token);
  let mut next = Zeroizing::new(tokens.refresh_token);
  let can_delete = tokens.scope.split_whitespace().any(|scope| scope == DELETE_SCOPE);
  if !tokens.token_type.eq_ignore_ascii_case("bearer")
    || !(1..=600).contains(&tokens.expires_in)
    || !SCOPE.split_whitespace().all(|s| tokens.scope.split_whitespace().any(|v| v == s))
    || (require_delete && !can_delete)
    || [&access, &next]
      .iter()
      .any(|s| s.is_empty() || s.len() > 2048 || !s.bytes().all(|b| b.is_ascii_graphic()))
    || refresh == Some(next.as_str())
  {
    return Err(failure.into());
  }
  Ok(LoginRes {
    access_token: std::mem::take(&mut *access),
    refresh_token: std::mem::take(&mut *next),
    expires_in: tokens.expires_in,
    can_delete,
  })
}

/// 使用一次性刷新令牌续期，串行化和持久化由胡桃账号 Store 负责。
/// @since Beta v0.14.4
#[tauri::command]
pub(crate) async fn hutao_refresh(
  window: WebviewWindow,
  refresh_token: String,
  use_proxy: bool,
) -> Result<LoginRes, String> {
  check_window(&window)?;
  let refresh = Zeroizing::new(refresh_token);
  let client = client(use_proxy).map_err(|_| REFRESH_RETRY)?;
  exchange(
    &client,
    &[("grant_type", "refresh_token"), ("client_id", CLIENT_ID), ("refresh_token", &refresh)],
    false,
  )
  .await
}

/// 构造固定资源路径。UID 和游标始终使用十进制字符串。
/// @since Beta v0.14.2
fn resource_request(
  client: &Client,
  request: &Resource,
) -> Result<reqwest::RequestBuilder, &'static str> {
  let decimal = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
  Ok(match request {
    Resource::Me => client.get(format!("{API}/me")),
    Resource::Profile => client.get(format!("{API}/profile")),
    Resource::Entries => client.get(format!("{API}/gacha/entries")),
    Resource::UploadStatus => client.get(format!("{API}/gacha/upload-status")),
    Resource::Records { uid, before_id } => {
      if !decimal(uid) || before_id.as_deref().is_some_and(|s| !decimal(s)) {
        return Err("无效的祈愿 UID 或记录 ID");
      }
      let mut url = format!("{API}/gacha/records/{uid}");
      if let Some(cursor) = before_id {
        url.push_str("?beforeId=");
        url.push_str(cursor);
      }
      client.get(url)
    }
    Resource::Upload { data } => client.post(format!("{API}/gacha/records")).json(data),
    Resource::Delete { uid } => {
      if !decimal(uid) {
        return Err("无效的祈愿 UID");
      }
      client.delete(format!("{API}/gacha/records/{uid}"))
    }
  })
}

/// 使用当前访问令牌请求资源。401 交由 Store 统一续期并重试。
/// @since Beta v0.14.2
#[tauri::command]
pub(crate) async fn hutao_request(
  window: WebviewWindow,
  access_token: String,
  request: Resource,
  use_proxy: bool,
) -> Result<Value, String> {
  check_window(&window)?;
  let token = Zeroizing::new(access_token);
  let is_upload_status = matches!(&request, Resource::UploadStatus);
  let is_delete = matches!(&request, Resource::Delete { .. });
  let response = resource_request(&client(use_proxy)?, &request)?
    .bearer_auth(token.as_str())
    .send()
    .await
    .map_err(|_| NETWORK)?;
  if response.status() == StatusCode::UNAUTHORIZED {
    return Err(REAUTH.into());
  }
  if is_upload_status
    && matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED)
  {
    return Ok(Value::Null);
  }
  if is_delete
    && matches!(response.status(), StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED)
  {
    return Err("当前胡桃云服务暂不支持删除祈愿记录".into());
  }
  if is_delete && response.status().is_success() && response.status() != StatusCode::NO_CONTENT {
    return Err("胡桃云删除接口响应异常".into());
  }
  if !response.status().is_success() {
    return Err(resource_error(response).await);
  }
  if matches!(&request, Resource::Me) {
    let identity = response.json::<Value>().await.map_err(|_| INVALID)?;
    let sub = identity["sub"].as_str().filter(|s| !s.is_empty()).ok_or(INVALID)?;
    return Ok(Value::String(sub.into()));
  }
  if is_delete {
    return Ok(Value::Null);
  }
  let payload = response.json::<Value>().await.map_err(|_| INVALID.to_owned())?;
  // null 仅用于标记旧服务未部署资格接口，不能将异常响应当作兼容信号。
  if is_upload_status && payload.is_null() {
    return Err(INVALID.into());
  }
  Ok(payload)
}
