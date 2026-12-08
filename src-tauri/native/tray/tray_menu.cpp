// 参照 bangumi_today 的原生托盘浮层；所有入口仅由 Tauri UI 线程调用。
// @since Beta v0.14.2
#include "tray_menu.h"
#include "tray_menu_renderer.h"

#include <commctrl.h>
#include <shellscalingapi.h>
#include <algorithm>
#include <memory>
#include <utility>

namespace {
using namespace TrayMenuLayout;
constexpr wchar_t kWindowClass[] = L"TeyvatGuide.TrayMenu";
constexpr int kActions = kButtonCount;

// 拥有窗口、原生按钮和当前这一次打开菜单的回调。
// @since Beta v0.14.2
class TrayMenu {
 public:
  // 先释放 Composition，再销毁其宿主窗口。
  // @since Beta v0.14.2
  ~TrayMenu() {
    Hide();
    renderer_.reset();
    if (window_) DestroyWindow(window_);
  }

  // 接管 context，直到取消、执行操作或显示失败时交还 Rust。
  // @since Beta v0.14.2
  bool Open(TrayMenuCallback callback, void* context, const TrayMenuInfo& info) {
    Hide();
    callback_ = callback;
    context_ = context;
    if (!renderer_) renderer_ = std::make_unique<TrayMenuRenderer>();
    logged_in_ = info.is_logged_in != 0;
    renderer_->SetAppInfo(info);
    if (Show()) return true;
    Hide();
    return false;
  }

  // 清空回调后再隐藏，避免 WM_ACTIVATE 重入导致重复释放 context。
  // @since Beta v0.14.2
  void Hide(unsigned int action = 0) noexcept {
    const auto callback = std::exchange(callback_, nullptr);
    void* context = std::exchange(context_, nullptr);
    const HWND captured = GetCapture();
    for (int i = 0; i < kActions; ++i) {
      if (captured && captured == buttons_[i]) ReleaseCapture();
      hovered_[i] = false;
      pressed_[i] = false;
    }
    if (window_) ShowWindow(window_, SW_HIDE);
    if (callback) callback(context, action);
  }

 private:
  // 在当前屏幕工作区内定位，使用该屏幕 DPI 缩放所有几何尺寸。
  // @since Beta v0.14.2
  bool Show() {
    POINT cursor{};
    if (!GetCursorPos(&cursor)) return false;
    const HMONITOR monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
    MONITORINFO info{sizeof(info)};
    if (!GetMonitorInfoW(monitor, &info)) return false;
    UINT dpi = 96, dpi_y = 96;
    GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &dpi, &dpi_y);
    const auto px = [dpi](int dip) { return MulDiv(dip, dpi, 96); };
    if (!window_) {
      INITCOMMONCONTROLSEX controls{sizeof(controls), ICC_WIN95_CLASSES};
      if (!InitCommonControlsEx(&controls)) return false;
      WNDCLASSW type{};
      type.lpfnWndProc = WindowProc;
      type.hInstance = GetModuleHandleW(nullptr);
      type.hCursor = LoadCursorW(nullptr, IDC_ARROW);
      type.lpszClassName = kWindowClass;
      if (!RegisterClassW(&type) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) return false;
      window_ = CreateWindowExW(
          WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
          kWindowClass, L"Teyvat Guide", WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
          cursor.x, cursor.y, 1, 1, nullptr, nullptr, GetModuleHandleW(nullptr), this);
      if (!window_) return false;
      for (int i = 0; i < kActions; ++i) {
        buttons_[i] = CreateWindowW(
            L"BUTTON", Label(i), WS_CHILD | WS_VISIBLE | BS_OWNERDRAW,
            0, 0, 0, 0, window_, reinterpret_cast<HMENU>(static_cast<INT_PTR>(i + 1)),
            GetModuleHandleW(nullptr), nullptr);
        if (!buttons_[i] || !SetWindowSubclass(buttons_[i], ButtonProc, i,
                                                reinterpret_cast<DWORD_PTR>(this))) {
          DestroyWindow(window_);
          window_ = nullptr;
          return false;
        }
      }
    }
    const int width = px(kWidth), height = px(kHeight), clearance = px(20);
    int x = cursor.x - width / 2;
    int y = cursor.y - height - clearance;
    if (y < info.rcWork.top) y = cursor.y + clearance;
    x = std::clamp(x, static_cast<int>(info.rcWork.left),
        std::max(static_cast<int>(info.rcWork.left), static_cast<int>(info.rcWork.right) - width));
    y = std::clamp(y, static_cast<int>(info.rcWork.top),
        std::max(static_cast<int>(info.rcWork.top), static_cast<int>(info.rcWork.bottom) - height));
    positioning_ = true;
    SetWindowPos(window_, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE);
    positioning_ = false;
    for (int i = 0; i < kActions; ++i) {
      const auto bounds = ButtonBounds(i, dpi);
      EnableWindow(buttons_[i], IsEnabled(i, logged_in_));
      SetWindowPos(buttons_[i], nullptr, bounds.left, bounds.top,
          bounds.right - bounds.left, bounds.bottom - bounds.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    if (!renderer_) renderer_ = std::make_unique<TrayMenuRenderer>();
    if (!renderer_->Initialize(window_, dpi) || !renderer_->Draw(hovered_, pressed_) || !callback_)
      return false;
    ShowWindow(window_, SW_SHOWNOACTIVATE);
    if (!SetForegroundWindow(window_)) return false;
    return true;
  }

  // 绘制失败时关闭浮层，下一次打开时重建渲染器。
  // @since Beta v0.14.2
  void Draw() {
    if (renderer_ && !renderer_->Draw(hovered_, pressed_)) Hide();
  }

  // 原生按钮负责命中检测、鼠标捕获和可访问名称。
  // @since Beta v0.14.2
  static LRESULT CALLBACK ButtonProc(HWND window, UINT message, WPARAM wparam,
                                      LPARAM lparam, UINT_PTR id, DWORD_PTR data) {
    auto* menu = reinterpret_cast<TrayMenu*>(data);
    const int action = static_cast<int>(id);
    switch (message) {
      case WM_ERASEBKGND: return 1;
      case WM_LBUTTONDOWN:
      case WM_LBUTTONDBLCLK:
        SetCapture(window);
        menu->pressed_[action] = true;
        InvalidateRect(menu->window_, nullptr, FALSE);
        return 0;
      case WM_LBUTTONUP:
        if (GetCapture() == window) {
          POINT cursor{};
          GetCursorPos(&cursor);
          RECT bounds{};
          GetWindowRect(window, &bounds);
          const bool activate = PtInRect(&bounds, cursor) != FALSE;
          menu->pressed_[action] = false;
          InvalidateRect(menu->window_, nullptr, FALSE);
          ReleaseCapture();
          if (activate) SendMessageW(GetParent(window), WM_COMMAND,
              MAKEWPARAM(GetDlgCtrlID(window), BN_CLICKED), reinterpret_cast<LPARAM>(window));
        }
        return 0;
      case WM_CAPTURECHANGED:
        if (menu->pressed_[action]) {
          menu->pressed_[action] = false;
          InvalidateRect(menu->window_, nullptr, FALSE);
        }
        return 0;
      case WM_MOUSEMOVE: {
        POINT cursor{};
        GetCursorPos(&cursor);
        RECT bounds{};
        GetWindowRect(window, &bounds);
        const bool hovered = PtInRect(&bounds, cursor) != FALSE;
        bool changed = menu->hovered_[action] != hovered;
        if (changed) {
          menu->hovered_[action] = hovered;
          if (hovered) {
            TRACKMOUSEEVENT tracking{sizeof(tracking), TME_LEAVE, window, 0};
            TrackMouseEvent(&tracking);
          }
        }
        if (GetCapture() == window) {
          changed |= menu->pressed_[action] != hovered;
          menu->pressed_[action] = hovered;
        }
        if (changed) InvalidateRect(menu->window_, nullptr, FALSE);
        return 0;
      }
      case WM_MOUSELEAVE:
        if (menu->hovered_[action]) {
          menu->hovered_[action] = false;
          InvalidateRect(menu->window_, nullptr, FALSE);
        }
        return 0;
      case WM_KEYDOWN:
      case WM_KEYUP:
      case WM_CHAR: return 0;
      case WM_NCDESTROY: RemoveWindowSubclass(window, ButtonProc, id); break;
    }
    return DefSubclassProc(window, message, wparam, lparam);
  }

  // 失焦、屏幕变化和关闭请求只收起菜单，不影响主窗口。
  // @since Beta v0.14.2
  static LRESULT CALLBACK WindowProc(HWND window, UINT message, WPARAM wparam, LPARAM lparam) {
    auto* menu = reinterpret_cast<TrayMenu*>(GetWindowLongPtrW(window, GWLP_USERDATA));
    if (message == WM_NCCREATE) {
      menu = static_cast<TrayMenu*>(reinterpret_cast<CREATESTRUCTW*>(lparam)->lpCreateParams);
      SetWindowLongPtrW(window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(menu));
    }
    if (!menu) return DefWindowProcW(window, message, wparam, lparam);
    switch (message) {
      case WM_NCCALCSIZE: if (wparam) return 0; break;
      case WM_NCHITTEST: return HTCLIENT;
      case WM_ERASEBKGND: return 1;
      case WM_PAINT: {
        PAINTSTRUCT paint{};
        BeginPaint(window, &paint);
        EndPaint(window, &paint);
        menu->Draw();
        return 0;
      }
      case WM_DRAWITEM: menu->Draw(); return TRUE;
      case WM_ACTIVATE:
        if (LOWORD(wparam) == WA_INACTIVE) menu->Hide();
        return 0;
      case WM_KEYDOWN:
        if (wparam == VK_ESCAPE) menu->Hide();
        return 0;
      case WM_SETTINGCHANGE:
      case WM_THEMECHANGED:
      case WM_SYSCOLORCHANGE:
      case WM_DWMCOMPOSITIONCHANGED:
        if (menu->renderer_) menu->renderer_->UpdateMaterial();
        InvalidateRect(window, nullptr, FALSE);
        return 0;
      case WM_CLOSE:
      case WM_DISPLAYCHANGE: menu->Hide(); return 0;
      case WM_DPICHANGED:
        if (!menu->positioning_) menu->Hide();
        return 0;
      case WM_COMMAND: {
        const int action = LOWORD(wparam);
        if (lparam && HIWORD(wparam) == BN_CLICKED && action >= 1 && action <= kActions &&
            IsEnabled(action - 1, menu->logged_in_))
          menu->Hide(Action(action - 1));
        return 0;
      }
    }
    return DefWindowProcW(window, message, wparam, lparam);
  }

  HWND window_ = nullptr;
  HWND buttons_[kActions] = {};
  std::unique_ptr<TrayMenuRenderer> renderer_;
  bool hovered_[kActions] = {};
  bool pressed_[kActions] = {};
  bool positioning_ = false;
  bool logged_in_ = false;
  TrayMenuCallback callback_ = nullptr;
  void* context_ = nullptr;
};

std::unique_ptr<TrayMenu> menu;
}  // namespace

// 不允许 C++ 异常跨越 FFI；失败时仍释放本次 context。
// @since Beta v0.14.2
extern "C" int teyvat_tray_menu_show(TrayMenuCallback callback, void* context,
                                    const TrayMenuInfo* info) {
  try {
    if (!menu) menu = std::make_unique<TrayMenu>();
    return menu->Open(callback, context, *info) ? 1 : 0;
  } catch (...) {
    if (menu) menu->Hide();
    else if (callback) callback(context, 0);
    return 0;
  }
}

// 左键显示主窗口前收起浮层。
// @since Beta v0.14.2
extern "C" void teyvat_tray_menu_hide() {
  if (menu) menu->Hide();
}

// 应用退出时在 UI 线程释放 Composition/COM 资源。
// @since Beta v0.14.2
extern "C" void teyvat_tray_menu_destroy() { menu.reset(); }
