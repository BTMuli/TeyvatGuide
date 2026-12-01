//! 管理 macOS WKWebView 的网页认证 Cookie 清理。
//! @since Beta v0.14.2

use super::account_cookies::should_delete_cookie;
use block2::RcBlock;
use objc2_foundation::{NSArray, NSHTTPCookie};
use objc2_web_kit::WKWebView;
use std::{
  ptr::NonNull,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::{RecvTimeoutError, channel},
  },
  time::Duration,
};
use tauri::WebviewWindow;

/// 通过 WKHTTPCookieStore 删除米游社认证 Cookie。
///
/// wry 的 `Cookie` 不保留 `StoragePartition`，分区 Cookie 经 `cookies()` 读出后
/// 重新构造再交给 `delete_cookie` 会因标识不完整而删除失败，清理结果里仍能读到旧凭据。
/// 这里直接删除 `getAllCookies` 返回的 `NSHTTPCookie`，保留分区标识，同时覆盖普通
/// Cookie 与第三方上下文产生的分区 Cookie。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `webview`: 米游社客户端窗口。
///
/// # 返回
/// - `Ok(())`: 认证 Cookie 已删除完成。
/// - `Err(String)`: 访问 WebView 或等待删除完成失败。
pub(super) fn delete_auth_cookies(webview: &WebviewWindow) -> Result<(), String> {
  let (tx, rx) = channel::<Result<(), String>>();
  webview
    .with_webview(move |platform| unsafe {
      let Some(wkwebview) = platform.inner().cast::<WKWebView>().as_ref() else {
        let _ = tx.send(Err("访问米游社 WebView 失败：未取得 WKWebView".to_string()));
        return;
      };
      let store = wkwebview.configuration().websiteDataStore().httpCookieStore();
      let store_for_delete = store.clone();
      let cookies = RcBlock::new(move |cookies: NonNull<NSArray<NSHTTPCookie>>| {
        let targets: Vec<_> = cookies
          .as_ref()
          .to_vec()
          .into_iter()
          .filter(|cookie| {
            let name = cookie.name().to_string();
            let domain = cookie.domain().to_string();
            should_delete_cookie(&name, &domain)
          })
          .collect();
        if targets.is_empty() {
          let _ = tx.send(Ok(()));
          return;
        }
        let remaining = Arc::new(AtomicUsize::new(targets.len()));
        for cookie in targets {
          let remaining = Arc::clone(&remaining);
          let tx = tx.clone();
          let completion = RcBlock::new(move || {
            if remaining.fetch_sub(1, Ordering::SeqCst) == 1 {
              let _ = tx.send(Ok(()));
            }
          });
          store_for_delete.deleteCookie_completionHandler(&cookie, Some(&completion));
        }
      });
      store.getAllCookies(&cookies);
    })
    .map_err(|error| format!("访问米游社 WebView 失败：{error}"))?;
  rx.recv_timeout(Duration::from_secs(10)).map_err(|error| match error {
    RecvTimeoutError::Timeout => "等待清理网页 Cookie 结果超时".to_string(),
    RecvTimeoutError::Disconnected => "清理网页 Cookie 结果通道已断开".to_string(),
  })?
}
