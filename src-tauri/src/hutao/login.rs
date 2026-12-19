//! 系统浏览器授权，随机值只在当前登录操作中有效。
//! @since Beta v0.14.4

use super::{
  API, CLIENT_ID, DELETE_SCOPE, DesktopAuth, LoginRes, SCOPE, check_window, client, exchange,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::oneshot;
use url::Url;
use zeroize::Zeroizing;

const REDIRECT: &str = "teyvatguide://oauth/hutao/callback";
const CANCELLED: &str = "已取消胡桃云授权";
const TIMEOUT: &str = "胡桃云授权超时，请重新登录";

/// 只向发起本次授权的命令交付一次回调。
/// @since Beta v0.14.2
pub(super) struct Pending {
  state: String,
  sender: oneshot::Sender<Result<String, &'static str>>,
}

/// 用系统随机源生成 43 个 Base64URL 字符。
/// @since Beta v0.14.2
fn secret() -> Result<String, &'static str> {
  let mut bytes = [0; 32];
  getrandom::fill(&mut bytes).map_err(|_| "无法生成胡桃云授权参数")?;
  Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// 构造绑定回调地址和 S256 挑战的浏览器地址。
/// @since Beta v0.14.2
/// @param state - 本次授权的随机状态
/// @param verifier - 本次授权的 PKCE 验证值
/// @param allow_delete - 是否申请删除祈愿记录权限
fn authorize_url(state: &str, verifier: &str, allow_delete: bool) -> Url {
  let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
  let scope = if allow_delete { format!("{SCOPE} {DELETE_SCOPE}") } else { SCOPE.to_owned() };
  let mut url = Url::parse(&format!("{API}/authorize")).expect("固定胡桃云授权地址");
  url.query_pairs_mut().extend_pairs([
    ("response_type", "code"),
    ("client_id", CLIENT_ID),
    ("redirect_uri", REDIRECT),
    ("scope", scope.as_str()),
    ("state", state),
    ("code_challenge_method", "S256"),
    ("code_challenge", &challenge),
  ]);
  url
}

/// 仅提取固定回调地址上不带片段且长度受限的查询串。
/// @since Beta v0.14.4
pub(crate) fn callback_query(raw: &str) -> Option<&str> {
  let query = raw.strip_prefix(REDIRECT)?.strip_prefix('?')?;
  (query.len() <= 2048 && !query.contains('#')).then_some(query)
}

/// 拒绝错配、重复、带片段的回调，错误 state 不消耗正在等待的授权。
/// @since Beta v0.14.4
fn parse_callback(raw: &str, expected: &str) -> Option<Result<String, &'static str>> {
  let query = callback_query(raw)?;
  let (mut state, mut code, mut error) = (None, None, None);
  for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
    let field = match key.as_ref() {
      "state" => &mut state,
      "code" => &mut code,
      "error" => &mut error,
      _ => continue,
    };
    if field.replace(value).is_some() {
      return None;
    }
  }
  if state.as_deref() != Some(expected) {
    return None;
  }
  match (code, error.as_deref()) {
    (Some(code), None) if !code.is_empty() => Some(Ok(code.into_owned())),
    (None, Some("access_denied")) => Some(Err(CANCELLED)),
    _ => Some(Err("胡桃云授权回调无效，请重新登录")),
  }
}

/// 在通用深链分发前截获 OAuth 地址，避免授权参数进入日志或路由。
/// @since Beta v0.14.2
pub(crate) fn handle_callback(app: &AppHandle, raw: &str) -> bool {
  if !raw.split(['?', '#']).next().is_some_and(|path| path.eq_ignore_ascii_case(REDIRECT)) {
    return false;
  }
  let auth = app.state::<DesktopAuth>();
  let mut pending = auth.pending.lock().unwrap_or_else(|e| e.into_inner());
  if let Some(attempt) = pending.as_ref()
    && let Some(result) = parse_callback(raw, &attempt.state)
    && let Some(attempt) = pending.take()
  {
    drop(pending);
    let _ = attempt.sender.send(result);
    if let Some(window) = app.get_webview_window("TeyvatGuide") {
      let _ = window.show();
      let _ = window.unminimize();
      let _ = window.set_focus();
    }
  }
  true
}

/// 打开外部浏览器等待回调，退出或超时时只清理自己的等待项。
/// @since Beta v0.14.2
/// @param allow_delete - 是否申请删除祈愿记录权限
#[tauri::command]
pub(crate) async fn hutao_login(
  window: WebviewWindow,
  auth: State<'_, DesktopAuth>,
  use_proxy: bool,
  allow_delete: bool,
) -> Result<LoginRes, String> {
  check_window(&window)?;
  let state = secret()?;
  let verifier = Zeroizing::new(secret()?);
  let url = authorize_url(&state, &verifier, allow_delete);
  let (sender, receiver) = oneshot::channel();
  {
    let mut pending = auth.pending.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = pending.replace(Pending { state: state.clone(), sender }) {
      let _ = old.sender.send(Err(CANCELLED));
    }
  }
  let result = match window.opener().open_url(url.as_str(), None::<&str>) {
    Ok(()) => match tokio::time::timeout(Duration::from_secs(300), receiver).await {
      Ok(Ok(result)) => result,
      _ => Err(TIMEOUT),
    },
    Err(_) => Err("无法打开系统浏览器，请重试"),
  };
  {
    let mut pending = auth.pending.lock().unwrap_or_else(|e| e.into_inner());
    if pending.as_ref().is_some_and(|p| p.state == state) {
      pending.take();
    }
  }
  let code = result?;
  let client = client(use_proxy)?;
  exchange(
    &client,
    &[
      ("grant_type", "authorization_code"),
      ("client_id", CLIENT_ID),
      ("redirect_uri", REDIRECT),
      ("code", &code),
      ("code_verifier", &verifier),
    ],
    allow_delete,
  )
  .await
}

/// 结束尚未返回应用的浏览器授权。
/// @since Beta v0.14.2
#[tauri::command]
pub(crate) fn hutao_cancel_login(
  window: WebviewWindow,
  auth: State<'_, DesktopAuth>,
) -> Result<(), String> {
  check_window(&window)?;
  if let Some(pending) = auth.pending.lock().unwrap_or_else(|e| e.into_inner()).take() {
    let _ = pending.sender.send(Err(CANCELLED));
  }
  Ok(())
}
