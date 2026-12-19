// 主模块，用于启动应用
// @since Beta v0.14.4

// 浏览器回调也会启动一个短暂的实例，调试构建同样不能自动创建控制台。
#![cfg_attr(windows, windows_subsystem = "windows")]

/// 启用 Windows 每显示器 DPI V2 感知。
///
/// @since Beta v0.11.3
#[cfg(target_os = "windows")]
fn enable_dpi_v2() {
  use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
  };

  unsafe {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
  }
}

/// 应用入口，初始化 Sentry、DPI 感知并启动 Tauri 运行时。
///
/// @since Beta v0.14.4
fn main() {
  #[cfg(all(windows, debug_assertions))]
  {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: 仅复用启动开发命令的父进程控制台，没有控制台时直接跳过。
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
  }
  let _guard = sentry::init((
    "https://8d59057c08ff381e1fccf3c9e97c6a6c@o4510617609175040.ingest.de.sentry.io/4510617659506768",
    sentry::ClientOptions::new().maybe_release(sentry::release_name!()).send_default_pii(true),
  ));
  #[cfg(target_os = "windows")]
  enable_dpi_v2();
  #[cfg(target_os = "linux")]
  unsafe {
    // Not unsafe if you don't use edition 2024
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
  }
  teyvat_guide_lib::run()
}
