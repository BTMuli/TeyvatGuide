//! 主模块，用于启动应用
//! @since Beta v0.14.4

mod client;
mod commands;
mod game;
mod hutao;
#[cfg(target_os = "windows")]
mod loopback;
mod plugins;
mod sync;
mod travelers_tales;
mod tray;
mod utils;
#[cfg(target_os = "windows")]
mod watchdog;
#[cfg(target_os = "windows")]
mod yae;

use crate::client::create_mhy_client;
use crate::commands::{
  app_fs_exists, app_fs_mkdir, app_fs_read_dir, app_fs_read_text_file, app_fs_write_text_file,
  clear_app_cache, clear_app_logs, create_window, destroy_window, destroy_window_by_label,
  ensure_user_data_dir, execute_js, execute_sql_transaction, get_dir_size, hide_main_window,
  init_app, is_in_admin, is_msix, is_process_running, quit_app, read_text_scale,
  resolve_external_path, trim_app_cache,
};
use crate::game::commands::{
  game_http_proxy_configure, game_installation_audio_usage, game_installation_choose,
  game_installation_inspect, game_installation_list, game_installation_locate,
  game_installation_uninstall, game_installation_unregister, game_is_running, game_launch,
  game_package_audio_plan, game_package_plan, game_package_snapshot, game_package_task_cleanup,
  game_stop,
};
#[cfg(target_os = "windows")]
use crate::game::commands::{
  game_install_cancel, game_install_draft_cancel, game_install_draft_create,
  game_install_draft_list, game_install_location_inspect, game_install_pause, game_install_plan,
  game_install_recover, game_install_start, game_install_status, game_package_apply,
  game_package_apply_space, game_package_cache_clear, game_package_cache_status,
  game_package_cancel, game_package_pause, game_package_pre_download_cache_status,
  game_package_recover, game_package_start, game_package_switch, game_package_switch_plan,
  game_package_task_history_list, game_package_task_list, game_package_task_remove,
  game_package_verify, game_package_verify_cancel, game_package_verify_clear,
  game_package_verify_status,
};
use crate::game::package::GamePackageManager;
use crate::travelers_tales::create_travelers_tales;
use tauri::{Emitter, Manager, Window, WindowEvent, generate_context, generate_handler};

// 子窗口 label 的数组
pub const SUB_WINDOW_LABELS: [&str; 4] =
  ["Sub_window", "Dev_JSON", "mhy_client", "travelers_tales"];

/// 统一处理主窗口与子窗口的关闭请求。
///
/// @since Beta v0.12.2
///
/// # 参数
/// - `app`: 触发事件的窗口。
/// - `event`: 窗口事件。
fn window_event_handler(app: &Window, event: &WindowEvent) {
  match event {
    WindowEvent::CloseRequested { api, .. } => {
      api.prevent_close();
      if app.label() == "TeyvatGuide" {
        // 主窗口：发送事件让前端根据配置决定是隐藏还是退出
        let _ = app.emit("main-window-close-requested", ());
      } else {
        // 子窗口：异步销毁，避免在事件循环内等待 destroy 完成而重入死锁。
        let app_handle = app.app_handle().clone();
        let label = app.label().to_string();
        tauri::async_runtime::spawn(async move {
          if let Err(error) = destroy_window_by_label(&app_handle, &label).await {
            log::warn!("[window] 销毁窗口 {label} 失败：{error}");
          }
        });
      }
    }
    _ => {}
  }
}

/// 允许普通权限进程通过单例消息投递协议参数。
///
/// 管理员终端启动开发实例时，浏览器唤起的协议进程是普通权限，单例插件的
/// `WM_COPYDATA` 默认会被 UIPI 拦截，导致 deep link 无法到达已经运行的应用。
///
/// @since Beta v0.14.2
#[cfg(all(target_os = "windows", debug_assertions))]
fn allow_lower_integrity_single_instance_messages() {
  use windows_sys::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilter, MSGFLT_ALLOW, WM_COPYDATA,
  };

  // SAFETY: 无参数指针，仅放宽当前开发进程接收 WM_COPYDATA 的 UIPI 过滤。
  let changed = unsafe { ChangeWindowMessageFilter(WM_COPYDATA, MSGFLT_ALLOW) };
  if changed == 0 {
    log::warn!("[deep-link] 无法允许普通权限进程投递单例参数：{}", std::io::Error::last_os_error());
  }
}

/// 在窗口显示前补齐任务栏图标，后台检查商店默认桌面快捷方式。
///
/// @since Beta v0.14.4
#[cfg(target_os = "windows")]
fn init_store_icons(window: Option<&tauri::WebviewWindow>) {
  use tauri_utils::platform::WINDOWS_APP_ICON_RESOURCE_ID;

  unsafe extern "C" {
    fn teyvat_ensure_taskbar_icon(window: *mut std::ffi::c_void, resource_id: u16);
    fn teyvat_repair_shortcut_icon() -> i32;
  }
  if let Some(hwnd) = window.and_then(|window| window.hwnd().ok()) {
    // SAFETY: setup 中同步使用主窗口句柄，原生函数不保留句柄。
    unsafe { teyvat_ensure_taskbar_icon(hwnd.0, WINDOWS_APP_ICON_RESOURCE_ID) };
  }
  if !is_in_admin() {
    tauri::async_runtime::spawn_blocking(|| {
      // SAFETY: 原生入口不接收指针，在当前线程内完成 COM 初始化和释放，返回 HRESULT。
      let result = unsafe { teyvat_repair_shortcut_icon() };
      if result < 0 {
        log::warn!("[MSIX] 无法修复桌面快捷方式图标：0x{result:08X}");
      }
    });
  }
}

/// 配置并启动 Tauri 应用。
///
/// @since Beta v0.14.4
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  #[cfg(target_os = "windows")]
  let store_build = is_msix();
  #[cfg(target_os = "windows")]
  {
    sentry::configure_scope(|scope| scope.set_tag("isMsStore", store_build));

    let args: Vec<String> = std::env::args().collect();
    let is_watchdog = args.iter().any(|a| a == "--watchdog");
    // 看门狗模式：不初始化 Tauri，不加载单例，纯等待 + 提权启动
    if is_watchdog {
      // 解析父进程 PID
      let mut ppid: u32 = 0;
      for a in &args {
        if let Some(rest) = a.strip_prefix("--ppid=") {
          if let Ok(v) = rest.parse::<u32>() {
            ppid = v;
          }
        }
      }
      // 等父进程退出后再 runas 启动管理员实例，传入 --elevated 标志
      let _ = watchdog::run_watchdog(ppid, "--elevated");
      // 看门狗退出
      return;
    }
  }

  // 正常应用实例：加载单例插件，防止多实例
  let mut builder = tauri::Builder::default();
  #[cfg(all(target_os = "windows", debug_assertions))]
  allow_lower_integrity_single_instance_messages();

  #[cfg(debug_assertions)]
  {
    builder = builder.plugin(tauri_plugin_connector::init());
  }

  // 只有在正常/管理员实例下才加载单例插件；看门狗不加载
  builder = builder.plugin(tauri_plugin_single_instance::init(move |app, argv, _cwd| {
    if argv.iter().skip(1).any(|arg| hutao::handle_callback(app, arg)) {
      return;
    }
    if let Err(e) = app.emit("active_deep_link", argv) {
      eprintln!("emit active_deep_link failed: {}", e);
    }
  }));
  #[cfg(target_os = "macos")]
  {
    builder = builder.plugin(tauri_plugin_clipboard_manager::init());
  }
  builder
    .manage(hutao::DesktopAuth::default())
    .manage(GamePackageManager::new())
    .on_window_event(move |app, event| window_event_handler(app, event))
    .plugin(tauri_plugin_notification::init())
    .plugin(tauri_plugin_deep_link::init())
    .plugin(tauri_plugin_cli::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_fs::init())
    .plugin(tauri_plugin_http::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_os::init())
    .plugin(tauri_plugin_process::init())
    .plugin(tauri_plugin_sql::Builder::default().build())
    .plugin(sync::init())
    .plugin(tauri_plugin_machine_uid::init())
    .plugin(plugins::custom_log::build_log_plugin())
    .setup(move |_app| {
      #[cfg(target_os = "macos")]
      {
        use tauri_plugin_deep_link::DeepLinkExt;
        let handle = _app.handle().clone();
        _app.deep_link().on_open_url(move |event| {
          for url in event.urls() {
            hutao::handle_callback(&handle, url.as_str());
          }
        });
      }
      // 开发模式不会经过安装器，需要主动把协议关联到当前调试可执行文件。
      #[cfg(all(debug_assertions, any(target_os = "windows", target_os = "linux")))]
      {
        use tauri_plugin_deep_link::DeepLinkExt;
        if let Err(error) = _app.deep_link().register_all() {
          log::warn!("[deep-link] 开发模式注册协议失败：{error}");
        }
      }
      // 创建系统托盘图标
      tray::create_tray(_app.handle())
        .expect("Failed to initialize system tray icon. Please check if the tray icon file exists and the system supports tray icons.");
      let _window = _app.get_webview_window("TeyvatGuide");
      #[cfg(target_os = "windows")]
      if store_build {
        init_store_icons(_window.as_ref());
      }
      #[cfg(target_os = "windows")]
      plugins::text_scale::init(_app.handle().clone());
      #[cfg(target_os = "windows")]
      plugins::uniwebview::init(_app.handle());
      #[cfg(debug_assertions)]
      if _window.is_some() {
        _window.unwrap().open_devtools();
      }
      Ok(())
    })
    .invoke_handler(generate_handler![
      hutao::hutao_request,
      hutao::login::hutao_login,
      hutao::login::hutao_cancel_login,
      hutao::hutao_refresh,
      tray::sync_tray_login,
      init_app,
      create_window,
      destroy_window,
      execute_js,
      execute_sql_transaction,
      get_dir_size,
      clear_app_cache,
      trim_app_cache,
      clear_app_logs,
      resolve_external_path,
      ensure_user_data_dir,
      app_fs_exists,
      app_fs_mkdir,
      app_fs_write_text_file,
      app_fs_read_text_file,
      app_fs_read_dir,
      create_mhy_client,
      create_travelers_tales,
      is_in_admin,
      hide_main_window,
      quit_app,
      read_text_scale,
      game_http_proxy_configure,
      game_installation_choose,
      game_installation_audio_usage,
      game_installation_inspect,
      game_installation_list,
      game_installation_locate,
      game_installation_uninstall,
      game_installation_unregister,
      #[cfg(target_os = "windows")]
      game_install_draft_create,
      #[cfg(target_os = "windows")]
      game_install_draft_list,
      #[cfg(target_os = "windows")]
      game_install_location_inspect,
      #[cfg(target_os = "windows")]
      game_install_draft_cancel,
      #[cfg(target_os = "windows")]
      game_install_plan,
      #[cfg(target_os = "windows")]
      game_install_start,
      #[cfg(target_os = "windows")]
      game_install_status,
      #[cfg(target_os = "windows")]
      game_install_recover,
      #[cfg(target_os = "windows")]
      game_install_cancel,
      #[cfg(target_os = "windows")]
      game_install_pause,
      game_is_running,
      game_launch,
      game_stop,
      game_package_snapshot,
      game_package_plan,
      game_package_audio_plan,
      #[cfg(target_os = "windows")]
      game_package_cache_status,
      #[cfg(target_os = "windows")]
      game_package_cache_clear,
      #[cfg(target_os = "windows")]
      game_package_switch_plan,
      #[cfg(target_os = "windows")]
      game_package_switch,
      #[cfg(target_os = "windows")]
      game_package_verify,
      #[cfg(target_os = "windows")]
      game_package_verify_status,
      #[cfg(target_os = "windows")]
      game_package_verify_cancel,
      #[cfg(target_os = "windows")]
      game_package_verify_clear,
      #[cfg(target_os = "windows")]
      game_package_start,
      #[cfg(target_os = "windows")]
      game_package_apply,
      #[cfg(target_os = "windows")]
      game_package_apply_space,
      #[cfg(target_os = "windows")]
      game_package_pre_download_cache_status,
      #[cfg(target_os = "windows")]
      game_package_cancel,
      #[cfg(target_os = "windows")]
      game_package_pause,
      #[cfg(target_os = "windows")]
      game_package_recover,
      #[cfg(target_os = "windows")]
      game_package_task_list,
      #[cfg(target_os = "windows")]
      game_package_task_history_list,
      #[cfg(target_os = "windows")]
      game_package_task_remove,
      game_package_task_cleanup,
      is_msix,
      is_process_running,
      #[cfg(target_os = "windows")]
      yae::call_yae_dll,
      #[cfg(target_os = "windows")]
      watchdog::run_with_admin,
      #[cfg(target_os = "windows")]
      loopback::enable_loopback_exemption
    ])
    .run(generate_context!())
    .expect("error while running tauri application");
}
