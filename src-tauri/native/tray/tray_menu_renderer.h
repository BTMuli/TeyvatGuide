// 紧凑 Fluent 托盘菜单的 Composition/D2D 渲染接口。
// @since Beta v0.14.2

#ifndef TEYVAT_GUIDE_TRAY_MENU_RENDERER_H_
#define TEYVAT_GUIDE_TRAY_MENU_RENDERER_H_

#include "tray_menu.h"

#include <windows.h>

#include <array>
#include <memory>

// 菜单使用固定 DIP 尺寸，父窗口负责根据当前屏幕 DPI 放置按钮。
// @since Beta v0.14.2
namespace TrayMenuLayout {
constexpr int kWidth = 216;
constexpr int kHeader = 56;
constexpr int kRow = 36;
constexpr int kFooter = 64;

// 菜单条目的稳定操作编号与显示内容；顺序变化不改变 Rust 回调编号。
// @since Beta v0.14.2
struct MenuItem {
  unsigned int action;
  wchar_t glyph;
  const wchar_t* label;
  int image_index = -1;
  bool requires_login = false;
};

constexpr std::array kListItems{
    MenuItem{1, L'\uE768', L"启动游戏", 0},
    MenuItem{4, L'\uE70B', L"实时便笺", 1, true},
    MenuItem{5, L'\uE9D9', L"战绩", 2, true},
};
constexpr std::array kFooterItems{
    MenuItem{2, L'\uE80F', L"显示窗口"},
    MenuItem{3, L'\uE7E8', L"退出应用"},
};
constexpr int kListItemCount = static_cast<int>(kListItems.size());
constexpr int kFooterItemCount = static_cast<int>(kFooterItems.size());
constexpr int kFooterTop = kHeader + kListItemCount * kRow;
constexpr int kHeight = kFooterTop + kFooter;
constexpr int kButtonCount = kListItemCount + kFooterItemCount;

// 返回按钮在菜单客户区内的像素边界。
// @since Beta v0.14.2
RECT ButtonBounds(int index, UINT dpi);

// 返回按钮的可访问文本。
// @since Beta v0.14.2
const wchar_t* Label(int index);

// 返回按钮对应的稳定操作编号，供 Rust 回调使用。
// @since Beta v0.14.2
unsigned int Action(int index);

// 未登录时禁用需要账号的条目，其余操作始终可用。
// @since Beta v0.14.2
bool IsEnabled(int index, bool is_logged_in);
}  // namespace TrayMenuLayout

// 在托盘菜单窗口中绘制 Mica Alt、文本、图标和按钮状态。
// @since Beta v0.14.2
class TrayMenuRenderer {
 public:
  // 创建渲染器状态。
  // @since Beta v0.14.2
  TrayMenuRenderer();

  // 释放 Composition 和 Direct2D 资源。
  // @since Beta v0.14.2
  ~TrayMenuRenderer();

  // 同步复制版本、菜单图像和登录状态。
  // @since Beta v0.14.2
  void SetAppInfo(const TrayMenuInfo& info);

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
