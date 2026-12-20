//! Windows 等平台使用物理像素定位，避免跨屏时沿用窗口缓存的旧 DPI。
//! @since Beta v0.14.4

use super::CenterMode;
use tauri::{LogicalSize, PhysicalPosition, PhysicalRect, PhysicalSize};

/// 目标工作区和客户区均以物理像素表示。
/// @since Beta v0.14.4
pub(super) struct Placement {
  pub(super) work_area: PhysicalRect<i32, u32>,
  pub(super) target_size: PhysicalSize<u32>,
}

impl Placement {
  /// 用目标屏的缩放因子计算最终物理尺寸，最小为 1 像素。
  /// @since Beta v0.14.4
  pub(super) fn new(work_area: PhysicalRect<i32, u32>, scale: f64, size: LogicalSize<f64>) -> Self {
    let size = size.to_physical::<u32>(scale);
    let target_size = PhysicalSize::new(size.width.max(1), size.height.max(1));
    Self { work_area, target_size }
  }

  /// 将探测客户区各边限制在工作区的一半以内，最小为 1 像素。
  /// @since Beta v0.14.4
  pub(super) fn probe_size(&self) -> PhysicalSize<u32> {
    let size = self.work_area.size;
    PhysicalSize::new(
      self.target_size.width.min((size.width / 2).max(1)),
      self.target_size.height.min((size.height / 2).max(1)),
    )
  }

  /// 使用有符号差值保留负偏移，整除向零取整，叠加屏幕原点时避免溢出。
  /// @since Beta v0.14.4
  pub(super) fn center_position(
    &self,
    outer: PhysicalSize<u32>,
    mode: CenterMode,
  ) -> PhysicalPosition<i32> {
    let offset = |available: u32, actual: u32| {
      let space = i64::from(available) - i64::from(actual);
      match mode {
        CenterMode::Probe => (space / 2) as i32,
        CenterMode::Clamped => (space.max(0) / 2) as i32,
      }
    };
    let PhysicalRect { position, size } = self.work_area;
    PhysicalPosition::new(
      position.x.saturating_add(offset(size.width, outer.width)),
      position.y.saturating_add(offset(size.height, outer.height)),
    )
  }
}

/// 读取包含边框和标题栏的物理尺寸。
/// @since Beta v0.14.4
#[cfg(not(target_os = "macos"))]
pub(super) fn outer_size(window: &tauri::WebviewWindow) -> tauri::Result<PhysicalSize<u32>> {
  window.outer_size()
}
