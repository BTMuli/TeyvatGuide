//! macOS 跨屏时使用 AppKit 逻辑坐标，避免用原屏的缩放因子解释目标屏的位置。
//! @since Beta v0.14.4

use super::CenterMode;
use tauri::{LogicalPosition, LogicalRect, LogicalSize, PhysicalRect};

/// 目标工作区和客户区均以逻辑点表示。
/// @since Beta v0.14.4
pub(super) struct Placement {
  pub(super) work_area: LogicalRect<f64, f64>,
  pub(super) target_size: LogicalSize<f64>,
}

impl Placement {
  /// 按目标屏的缩放因子换算工作区，保留请求的逻辑尺寸。
  /// @since Beta v0.14.4
  pub(super) fn new(
    area: PhysicalRect<i32, u32>,
    scale: f64,
    target_size: LogicalSize<f64>,
  ) -> Self {
    let work_area =
      LogicalRect { position: area.position.to_logical(scale), size: area.size.to_logical(scale) };
    Self { work_area, target_size }
  }

  /// 将探测客户区各边限制在工作区的一半以内，最小为 1 点。
  /// @since Beta v0.14.4
  pub(super) fn probe_size(&self) -> LogicalSize<f64> {
    let size = self.work_area.size;
    LogicalSize::new(
      self.target_size.width.min(size.width / 2.0).max(1.0),
      self.target_size.height.min(size.height / 2.0).max(1.0),
    )
  }

  /// 按实际外框计算左上角，逻辑偏移量四舍五入到整点。
  /// @since Beta v0.14.4
  pub(super) fn center_position(
    &self,
    outer: LogicalSize<f64>,
    mode: CenterMode,
  ) -> LogicalPosition<f64> {
    let offset = |space: f64| match mode {
      CenterMode::Probe => (space / 2.0).round(),
      CenterMode::Clamped => (space.max(0.0) / 2.0).round(),
    };
    let LogicalRect { position, size } = self.work_area;
    LogicalPosition::new(
      position.x + offset(size.width - outer.width),
      position.y + offset(size.height - outer.height),
    )
  }
}

/// 窗口跨屏后按其当前实际缩放换算外框，不能假设它已切换到目标屏。
/// @since Beta v0.14.4
#[cfg(target_os = "macos")]
pub(super) fn outer_size(window: &tauri::WebviewWindow) -> tauri::Result<LogicalSize<f64>> {
  let scale = super::normalize_scale_factor(window.scale_factor()?);
  Ok(window.outer_size()?.to_logical(scale))
}
