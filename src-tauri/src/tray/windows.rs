//! Windows 原生 Mica 托盘菜单的 UI 线程调度与操作回调。
//! @since Beta v0.14.2

use std::ffi::c_void;
use tauri::{AppHandle, Manager, Runtime, menu::Menu};

unsafe extern "C" {
  fn teyvat_tray_menu_show(
    callback: unsafe extern "C" fn(*mut c_void, u32),
    context: *mut c_void,
  ) -> i32;
  fn teyvat_tray_menu_hide();
  fn teyvat_tray_menu_destroy();
}

/// 注册退出清理；Tauri 的生命周期事件在 UI 线程执行。
///
/// @since Beta v0.14.2
pub(super) fn init<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
  app.plugin(
    tauri::plugin::Builder::<R>::new("native-tray-menu")
      .on_event(|_, event| {
        if matches!(event, tauri::RunEvent::Exit) {
          // SAFETY: 原生窗口只在 UI 线程创建、操作和销毁。
          unsafe { teyvat_tray_menu_destroy() };
        }
      })
      .build(),
  )
}

/// 收回原生菜单持有的 AppHandle；每次打开恰好回调一次。
///
/// @since Beta v0.14.2
unsafe extern "C" fn on_action<R: Runtime>(context: *mut c_void, action: u32) {
  // SAFETY: context 来自 show 中的 Box::into_raw，C++ 在回调前清空它，禁止重复回调。
  let app = unsafe { Box::from_raw(context.cast::<AppHandle<R>>()) };
  let action = match action {
    1 => "launch",
    2 => "show",
    3 => "quit",
    _ => return,
  };
  super::handle_menu_action(&app, action);
}

/// 打开原生菜单；初始化失败时使用原有系统菜单。
///
/// @since Beta v0.14.2
pub(super) fn show<R: Runtime>(app: &AppHandle<R>, fallback: &Menu<R>) {
  let handle = app.clone();
  let fallback = fallback.clone();
  if let Err(error) = app.run_on_main_thread(move || {
    let context = Box::into_raw(Box::new(handle.clone())).cast::<c_void>();
    // SAFETY: UI 线程调用；无论成功、取消或失败，原生代码都会将 context 回调归还。
    let shown = unsafe { teyvat_tray_menu_show(on_action::<R>, context) };
    if shown == 0 {
      log::warn!("[tray] 原生菜单初始化失败，回退系统菜单");
      if let Some(window) = handle.get_webview_window("TeyvatGuide") {
        if let Err(error) = window.popup_menu(&fallback) {
          log::warn!("[tray] 打开系统菜单失败：{error}");
        }
      }
    }
  }) {
    log::warn!("[tray] 调度原生菜单失败：{error}");
  }
}

/// 显示主窗口前收起托盘菜单。
///
/// @since Beta v0.14.2
pub(super) fn hide<R: Runtime>(app: &AppHandle<R>) {
  if let Err(error) = app.run_on_main_thread(|| {
    // SAFETY: 调度到原生窗口所属的 UI 线程。
    unsafe { teyvat_tray_menu_hide() };
  }) {
    log::warn!("[tray] 收起原生菜单失败：{error}");
  }
}
