//! 跨屏定位的坐标换算与居中边界回归。
//! @since Beta v0.14.4

use super::{CenterMode, macos, normalize_scale_factor, physical};
use tauri::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalRect, PhysicalSize};

/// 构造指定物理原点和分辨率的工作区。
/// @since Beta v0.14.4
fn area(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
  PhysicalRect { position: PhysicalPosition::new(x, y), size: PhysicalSize::new(width, height) }
}

/// 主屏、偏移副屏和负坐标副屏使用相同的物理居中规则。
/// @since Beta v0.14.4
#[test]
fn calculates_centered_position_across_monitors() {
  for (work_area, expected) in [
    (area(0, 0, 1920, 1040), (480, 160)),
    (area(2560, 120, 1920, 1040), (3040, 280)),
    (area(-1920, -1080, 1920, 1040), (-1440, -920)),
    (area(-1920, 0, 800, 600), (-1920, 0)),
    (area(-1920, 0, 1921, 1041), (-1440, 160)),
  ] {
    let placement = physical::Placement::new(work_area, 1.0, LogicalSize::new(960.0, 720.0));
    assert_eq!(
      placement.center_position(placement.target_size, CenterMode::Clamped),
      PhysicalPosition::from(expected),
    );
  }
}

/// 高缩放主屏切往左侧竖屏时，探测尺寸和最终尺寸均以目标屏为准。
/// @since Beta v0.14.4
#[test]
fn calculates_physical_transfer_probe_for_mixed_dpi_windows() {
  let work_area = area(-1080, 0, 1080, 1920);
  let size = LogicalSize::new(960.0, 720.0);
  let placement = physical::Placement::new(work_area, 1.0, size);
  assert_eq!(placement.probe_size(), PhysicalSize::new(540, 720));
  assert_eq!(placement.target_size, PhysicalSize::new(960, 720));
  let scaled = physical::Placement::new(work_area, 2.5, size);
  assert_eq!(scaled.probe_size(), PhysicalSize::new(540, 960));
  assert_eq!(scaled.target_size, PhysicalSize::new(2400, 1800));

  let outer = PhysicalSize::new(2000, 1500);
  assert_eq!(
    placement.center_position(outer, CenterMode::Probe),
    PhysicalPosition::new(-1540, 210),
  );
  assert_eq!(
    placement.center_position(outer, CenterMode::Clamped),
    PhysicalPosition::new(-1080, 210),
  );
}

/// macOS 在 1 倍和 2 倍目标屏上使用相同的逻辑坐标，外框偏移四舍五入。
/// @since Beta v0.14.4
#[test]
fn calculates_logical_transfer_and_center_for_macos() {
  let size = LogicalSize::new(960.0, 720.0);
  for (work_area, scale) in [(area(1920, 25, 1920, 1055), 1.0), (area(3840, 50, 3840, 2110), 2.0)] {
    let placement = macos::Placement::new(work_area, scale, size);
    assert_eq!(placement.work_area.position, LogicalPosition::new(1920.0, 25.0));
    assert_eq!(placement.target_size, size);
    assert_eq!(placement.probe_size(), LogicalSize::new(960.0, 527.5));
    assert_eq!(
      placement.center_position(LogicalSize::new(960.0, 748.0), CenterMode::Clamped),
      LogicalPosition::new(2400.0, 179.0),
    );
  }

  let placement = macos::Placement::new(area(-800, 0, 800, 1280), 1.0, size);
  let outer = LogicalSize::new(1280.0, 800.0);
  assert_eq!(
    placement.center_position(outer, CenterMode::Probe),
    LogicalPosition::new(-1040.0, 240.0),
  );
  assert_eq!(
    placement.center_position(outer, CenterMode::Clamped),
    LogicalPosition::new(-800.0, 240.0),
  );
}

/// 非法或不可用的缩放比例回退到 1 倍。
/// @since Beta v0.14.4
#[test]
fn normalizes_invalid_scale_factors() {
  for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
    assert_eq!(normalize_scale_factor(scale), 1.0);
  }
  assert_eq!(normalize_scale_factor(2.0), 2.0);
}
