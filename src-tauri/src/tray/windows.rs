//! Windows 原生托盘菜单的 UI 线程调度、图像缓存与操作回调。
//! @since Beta v0.14.2

use std::{
  ffi::c_void,
  sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
  },
};
use tauri::{AppHandle, Manager, Runtime, menu::Menu};

unsafe extern "C" {
  fn teyvat_tray_menu_show(
    callback: unsafe extern "C" fn(*mut c_void, u32),
    context: *mut c_void,
    info: *const NativeTrayMenuInfo,
  ) -> i32;
  fn teyvat_tray_menu_hide();
  fn teyvat_tray_menu_destroy();
}

/// 与 C++ TrayMenuInfo 一致的同步借用视图，不包含账号或凭据。
///
/// @since Beta v0.14.2
#[repr(C)]
struct NativeTrayMenuInfo {
  version: *const u16,
  store_badge: *const u8,
  menu_icons: *const u8,
  image_size: u32,
  image_count: u32,
  is_logged_in: u32,
}

/// 缓存版本文本和菜单图片；BGRA 像素已预乘 alpha，供原生渲染器复制。
///
/// @since Beta v0.14.2
struct TrayMenuInfo {
  version: Vec<u16>,
  store_badge: Vec<u8>,
  menu_icons: Vec<u8>,
}

const MENU_ICON_SIZE: u32 = 64;
static MENU_INFO: OnceLock<TrayMenuInfo> = OnceLock::new();
static LOGGED_IN: AtomicBool = AtomicBool::new(false);

/// 同步前端登录状态；仅影响菜单可用性，不承载认证凭据。
///
/// @since Beta v0.14.2
pub(super) fn set_logged_in(is_logged_in: bool) {
  LOGGED_IN.store(is_logged_in, Ordering::Release);
}

/// 解码项目内的图片并生成正方形预乘 BGRA 像素，失败时保留透明占位。
///
/// @since Beta v0.14.2
fn decode_menu_icon(name: &str, bytes: &[u8]) -> Vec<u8> {
  let image = match image::load_from_memory(bytes) {
    Ok(image) => image,
    Err(error) => {
      log::warn!("[tray] 解码{name}图标失败：{error}");
      return vec![0; (MENU_ICON_SIZE * MENU_ICON_SIZE * 4) as usize];
    }
  };
  let mut pixels = image
    .resize_exact(MENU_ICON_SIZE, MENU_ICON_SIZE, image::imageops::FilterType::Lanczos3)
    .into_rgba8()
    .into_raw();
  for pixel in pixels.chunks_exact_mut(4) {
    pixel.swap(0, 2);
    let alpha = u16::from(pixel[3]);
    for channel in &mut pixel[..3] {
      *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
    }
  }
  pixels
}

/// 复用应用版本和 MSIX 来源判断，仅在首次显示时解码项目现有图标。
///
/// @since Beta v0.14.2
fn menu_info<R: Runtime>(app: &AppHandle<R>) -> &'static TrayMenuInfo {
  MENU_INFO.get_or_init(|| {
    let version =
      format!("v{}", app.package_info().version).encode_utf16().chain(std::iter::once(0)).collect();
    let store_badge = if crate::commands::is_msix() {
      decode_menu_icon(
        "商店",
        include_bytes!("../../../public/platforms/other/microsoft-store.webp"),
      )
    } else {
      Vec::new()
    };
    let menu_assets: [(&str, &[u8]); 3] = [
      ("原神", include_bytes!("../../../public/platforms/mhy/ys.webp")),
      ("实时便笺", include_bytes!("../../../public/icon/material/106.webp")),
      ("战绩", include_bytes!("../../../public/UI/nav/subRecord.webp")),
    ];
    let menu_icons =
      menu_assets.into_iter().flat_map(|(name, bytes)| decode_menu_icon(name, bytes)).collect();
    TrayMenuInfo { version, store_badge, menu_icons }
  })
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
    4 if LOGGED_IN.load(Ordering::Acquire) => "daily_note",
    5 if LOGGED_IN.load(Ordering::Acquire) => "game_record",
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
    let info = menu_info(&handle);
    let context = Box::into_raw(Box::new(handle.clone())).cast::<c_void>();
    let native_info = NativeTrayMenuInfo {
      version: info.version.as_ptr(),
      store_badge: if info.store_badge.is_empty() {
        std::ptr::null()
      } else {
        info.store_badge.as_ptr()
      },
      menu_icons: info.menu_icons.as_ptr(),
      image_size: MENU_ICON_SIZE,
      image_count: (info.menu_icons.len() / (MENU_ICON_SIZE * MENU_ICON_SIZE * 4) as usize) as u32,
      is_logged_in: u32::from(LOGGED_IN.load(Ordering::Acquire)),
    };
    // SAFETY: 在 UI 线程调用；repr(C) 布局一致，版本以 NUL 结尾，图片为连续预乘 BGRA。
    // C++ 同步复制应用信息，无论成功、取消或失败，均负责归还 context。
    let shown = unsafe { teyvat_tray_menu_show(on_action::<R>, context, &native_info) };
    if shown == 0 {
      for id in ["daily_note", "game_record"] {
        if let Some(tauri::menu::MenuItemKind::MenuItem(item)) = fallback.get(id) {
          if let Err(error) = item.set_enabled(native_info.is_logged_in != 0) {
            log::warn!("[tray] 更新{id}菜单状态失败：{error}");
          }
        }
      }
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
