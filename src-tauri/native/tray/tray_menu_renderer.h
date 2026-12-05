// 紧凑 Fluent 托盘菜单的 Composition/D2D 渲染接口。
// @since Beta v0.14.2

#ifndef TEYVAT_GUIDE_TRAY_MENU_RENDERER_H_
#define TEYVAT_GUIDE_TRAY_MENU_RENDERER_H_

#include <windows.h>

#include <memory>

// 菜单使用固定 DIP 尺寸，父窗口负责根据当前屏幕 DPI 放置按钮。
// @since Beta v0.14.2
namespace TrayMenuLayout {
constexpr int kWidth = 216;
constexpr int kHeader = 48;
constexpr int kRow = 36;
constexpr int kFooter = 56;
constexpr int kHeight = kHeader + kRow + kFooter;
constexpr int kButtonCount = 3;

// 返回按钮在菜单客户区内的像素边界。
// @since Beta v0.14.2
RECT ButtonBounds(int index, UINT dpi);

// 返回按钮的可访问文本。
// @since Beta v0.14.2
const wchar_t* Label(int index);
}  // namespace TrayMenuLayout

// 在托盘菜单窗口中绘制 Mica、文本、图标和按钮状态。
// @since Beta v0.14.2
class TrayMenuRenderer {
 public:
  // 创建渲染器状态。
  // @since Beta v0.14.2
  TrayMenuRenderer();

  // 释放 Composition 和 Direct2D 资源。
  // @since Beta v0.14.2
  ~TrayMenuRenderer();

  // 初始化指定窗口和 DPI 的渲染表面。
  // @since Beta v0.14.2
  bool Initialize(HWND window, UINT dpi);

  // 根据系统外观更新窗口材质。
  // @since Beta v0.14.2
  void UpdateMaterial();

  // 绘制菜单及其交互状态。
  // @since Beta v0.14.2
  bool Draw(const bool (&hovered)[TrayMenuLayout::kButtonCount],
            const bool (&pressed)[TrayMenuLayout::kButtonCount]);

 private:
  struct Impl;
  std::unique_ptr<Impl> impl_;
};

#endif  // TEYVAT_GUIDE_TRAY_MENU_RENDERER_H_
