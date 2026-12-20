//! 子窗口的显示器选择、跨屏迁移和工作区居中。
//! @since Beta v0.14.4

#[cfg(any(target_os = "macos", test))]
mod macos;
#[cfg(any(not(target_os = "macos"), test))]
mod physical;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(target_os = "macos"))]
use physical as platform;
use platform::Placement;
use tauri::{LogicalSize, Manager, Monitor, WebviewWindow};

/// 探测时尽量增大窗口与目标屏的相交面积，最终定位时保证标题栏可见。
/// @since Beta v0.14.4
#[derive(Clone, Copy)]
enum CenterMode {
  Probe,
  Clamped,
}

/// 优先跟随调用窗口，其次为主窗口、系统主屏和首个可用显示器。
/// @since Beta v0.14.4
pub(crate) fn resolve_anchor_monitor(caller: &WebviewWindow) -> Option<Monitor> {
  let app = caller.app_handle();
  caller
    .current_monitor()
    .ok()
    .flatten()
    .or_else(|| app.get_webview_window("TeyvatGuide")?.current_monitor().ok().flatten())
    .or_else(|| fallback_monitor(caller))
}

/// 无法获取窗口所在屏幕时，优先使用系统主屏，再取首个可用显示器。
/// @since Beta v0.14.4
pub(crate) fn fallback_monitor(window: &WebviewWindow) -> Option<Monitor> {
  let app = window.app_handle();
  app.primary_monitor().ok().flatten().or_else(|| app.available_monitors().ok()?.into_iter().next())
}

/// 无效的显示器或窗口缩放因子按 1 倍处理。
/// @since Beta v0.14.4
fn normalize_scale_factor(scale: f64) -> f64 {
  if scale.is_finite() && scale > 0.0 { scale } else { 1.0 }
}

/// 通过系统报告的名称、位置、分辨率和缩放判断窗口是否已进入目标屏。
/// @since Beta v0.14.4
fn window_matches_monitor(window: &WebviewWindow, target: &Monitor) -> bool {
  window.current_monitor().ok().flatten().is_some_and(|current| {
    current.name() == target.name()
      && current.position() == target.position()
      && current.size() == target.size()
      && (current.scale_factor() - target.scale_factor()).abs() < f64::EPSILON
  })
}

/// 先缩小窗口再迁移，避免大窗口跨屏后仍有大部分面积留在原屏。
/// @since Beta v0.14.4
fn transfer_window(
  window: &WebviewWindow,
  target: &Monitor,
  placement: &Placement,
) -> tauri::Result<()> {
  window.set_size(placement.probe_size())?;
  window.set_position(placement.work_area.position)?;
  if window_matches_monitor(window, target) {
    return Ok(());
  }

  // 最小尺寸限制可能使窗口无法缩至探测尺寸，此时按实际外框对齐中心。
  let outer = platform::outer_size(window)?;
  window.set_position(placement.center_position(outer, CenterMode::Probe))?;
  if !window_matches_monitor(window, target) {
    log::warn!("[window] 跨屏移动后系统仍未选中目标显示器：{:?}", target.name());
  }
  Ok(())
}

/// 按目标屏的缩放设置客户区尺寸，再测量外框并居中。没有显示器信息时由 Tauri 居中。
/// @since Beta v0.14.4
pub(crate) fn center_window_on_monitor(
  window: &WebviewWindow,
  monitor: Option<&Monitor>,
  logical_size: (f64, f64),
) -> tauri::Result<()> {
  let size = LogicalSize::from(logical_size);
  let Some(target) = monitor else {
    window.set_size(size)?;
    return window.center();
  };
  let scale = normalize_scale_factor(target.scale_factor());
  let placement = Placement::new(*target.work_area(), scale, size);
  if !window_matches_monitor(window, target) {
    transfer_window(window, target, &placement)?;
  }
  window.set_size(placement.target_size)?;
  let outer = platform::outer_size(window)?;
  window.set_position(placement.center_position(outer, CenterMode::Clamped))
}

#[cfg(test)]
mod tests;
