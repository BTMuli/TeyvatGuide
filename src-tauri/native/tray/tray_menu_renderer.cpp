// 使用 Windows Composition、Direct2D 和 Mica Alt 绘制紧凑托盘菜单。
// @since Beta v0.14.2

#include "tray_menu_renderer.h"

#include <d2d1_1.h>
#include <d3d11.h>
#include <dispatcherqueue.h>
#include <dwmapi.h>
#include <dwrite.h>
#include <wincodec.h>
#include <windows.ui.composition.interop.h>
#include <winreg.h>

#include <cwchar>
#include <string>
#include <vector>

#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Graphics.DirectX.h>
#include <winrt/Windows.System.h>
#include <winrt/Windows.UI.Composition.Desktop.h>

namespace {

using namespace TrayMenuLayout;
using namespace winrt::Windows::Foundation;
using namespace winrt::Windows::UI::Composition;

constexpr float kRadius = 8.0f;
constexpr int kAppIconResourceId = 32512;
constexpr int kAppIconSourceSize = 256;
constexpr wchar_t kPersonalizeKey[] =
    L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";

// 从中间菜单与底部按钮配置中读取条目。
// @since Beta v0.14.2
const MenuItem* MenuItemAt(int index) {
  if (index < 0 || index >= kButtonCount) return nullptr;
  if (index < kListItemCount) return &kListItems[index];
  return &kFooterItems[index - kListItemCount];
}

// 中间菜单逐行排列，底部按钮等宽排列；高度随菜单条目数变化。
// @since Beta v0.14.2
D2D1_RECT_F ButtonRect(int index) {
  if (index >= 0 && index < kButtonCount) {
    if (index < kListItemCount) {
      const float top = static_cast<float>(kHeader + index * kRow);
      return D2D1::RectF(0, top, kWidth, top + kRow);
    }
    constexpr float width = static_cast<float>(kWidth) / kFooterItemCount;
    const float left = (index - kListItemCount) * width;
    return D2D1::RectF(left, kFooterTop, left + width, kHeight);
  }
  return D2D1::RectF(0, 0, 0, 0);
}

// 读取 Windows 应用主题偏好；缺少注册表值时使用浅色回退。
// @since Beta v0.14.2
bool IsDarkTheme() noexcept {
  DWORD light_theme = 1;
  DWORD size = sizeof(light_theme);
  const LSTATUS status = RegGetValueW(
      HKEY_CURRENT_USER, kPersonalizeKey, L"AppsUseLightTheme", RRF_RT_REG_DWORD,
      nullptr, &light_theme, &size);
  return status == ERROR_SUCCESS && light_theme == 0;
}

}  // namespace

RECT TrayMenuLayout::ButtonBounds(int index, UINT dpi) {
  const auto bounds = ButtonRect(index);
  const auto px = [dpi](float dip) {
    return MulDiv(static_cast<int>(dip), static_cast<int>(dpi), 96);
  };
  return {px(bounds.left), px(bounds.top), px(bounds.right), px(bounds.bottom)};
}

const wchar_t* TrayMenuLayout::Label(int index) {
  const auto* item = MenuItemAt(index);
  return item ? item->label : L"";
}

// 将布局索引映射到稳定的操作编号。
// @since Beta v0.14.2
unsigned int TrayMenuLayout::Action(int index) {
  const auto* item = MenuItemAt(index);
  return item ? item->action : 0;
}

// 可用状态同时用于原生按钮命中与绘制，避免置灰条目仍可触发。
// @since Beta v0.14.2
bool TrayMenuLayout::IsEnabled(int index, bool is_logged_in) {
  const auto* item = MenuItemAt(index);
  return item && (!item->requires_login || is_logged_in);
}

// Composition、Direct2D 和菜单状态的内部资源集合。
// @since Beta v0.14.2
struct TrayMenuRenderer::Impl {
  HWND window = nullptr;
  UINT dpi = 0;
  bool dark_theme = false;
  bool backdrop_enabled = false;
  bool apartment_initialized = false;
  winrt::Windows::System::DispatcherQueueController queue{nullptr};
  Compositor compositor{nullptr};
  Desktop::DesktopWindowTarget target{nullptr};
  CompositionDrawingSurface surface{nullptr};
  winrt::com_ptr<IWICFormatConverter> icon_pixels;
  winrt::com_ptr<ID2D1Bitmap> icon_bitmap;
  std::wstring version;
  std::vector<unsigned char> store_badge_pixels;
  unsigned int image_size = 0;
  winrt::com_ptr<ID2D1Bitmap> store_badge_bitmap;
  std::vector<unsigned char> menu_icon_pixels;
  std::vector<winrt::com_ptr<ID2D1Bitmap>> menu_icon_bitmaps;
  bool logged_in = false;
  winrt::com_ptr<IDWriteTextFormat> heading;
  winrt::com_ptr<IDWriteTextFormat> version_label;
  winrt::com_ptr<IDWriteTextFormat> row_label;
  winrt::com_ptr<IDWriteTextFormat> footer_label;
  winrt::com_ptr<IDWriteTextFormat> icon;

  // 关闭 DispatcherQueue 并释放 Composition 资源。
  // @since Beta v0.14.2
  ~Impl() {
    Reset();
    if (queue) {
      bool quit = false;
      int quit_code = 0;
      try {
        const auto shutdown = queue.ShutdownQueueAsync();
        const ULONGLONG deadline = GetTickCount64() + 2000;
        while (shutdown.Status() == winrt::Windows::Foundation::AsyncStatus::Started &&
               GetTickCount64() < deadline) {
          MsgWaitForMultipleObjectsEx(0, nullptr, 20, QS_ALLINPUT,
                                      MWMO_INPUTAVAILABLE);
          MSG message{};
          while (PeekMessageW(&message, nullptr, 0, 0, PM_REMOVE)) {
            if (message.message == WM_QUIT) {
              quit = true;
              quit_code = static_cast<int>(message.wParam);
            } else {
              TranslateMessage(&message);
              DispatchMessageW(&message);
            }
          }
        }
      } catch (const winrt::hresult_error& error) {
        OutputDebugStringW(error.message().c_str());
      }
      queue = nullptr;
      if (quit) {
        PostQuitMessage(quit_code);
      }
    }
    if (apartment_initialized) {
      winrt::uninit_apartment();
    }
  }

  // 将可能半初始化的 Composition 资源恢复到可重试状态。
  // @since Beta v0.14.2
  void Reset() noexcept {
    window = nullptr;
    dpi = 0;
    backdrop_enabled = false;
    icon_bitmap = nullptr;
    store_badge_bitmap = nullptr;
    for (auto& bitmap : menu_icon_bitmaps) bitmap = nullptr;
    icon_pixels = nullptr;
    heading = nullptr;
    version_label = nullptr;
    row_label = nullptr;
    footer_label = nullptr;
    icon = nullptr;
    surface = nullptr;
    if (target) {
      try {
        target.Close();
      } catch (const winrt::hresult_error&) {
      }
    }
    target = nullptr;
    if (compositor) {
      try {
        compositor.Close();
      } catch (const winrt::hresult_error&) {
      }
    }
    compositor = nullptr;
  }

  // 设置系统 Mica Alt、暗色模式、圆角和边框；Mica Alt 不可用时尝试 Acrylic。
  // @since Beta v0.14.2
  void UpdateMaterial(HWND hwnd) noexcept {
    dark_theme = IsDarkTheme();

    constexpr DWORD kImmersiveDarkMode = 20;
    const BOOL dark = dark_theme ? TRUE : FALSE;
    DwmSetWindowAttribute(hwnd, kImmersiveDarkMode, &dark, sizeof(dark));

    constexpr DWORD kSystemBackdrop = 38;
    constexpr int kMicaAlt = 4;  // DWMSBT_TABBEDWINDOW
    backdrop_enabled = SUCCEEDED(DwmSetWindowAttribute(
        hwnd, kSystemBackdrop, &kMicaAlt, sizeof(kMicaAlt)));
    if (!backdrop_enabled) {
      constexpr int kAcrylic = 3;  // DWMSBT_TRANSIENTWINDOW
      backdrop_enabled = SUCCEEDED(DwmSetWindowAttribute(
          hwnd, kSystemBackdrop, &kAcrylic, sizeof(kAcrylic)));
    }

    constexpr DWORD kCornerPreference = 33;
    constexpr DWORD kRound = 2;
    DwmSetWindowAttribute(hwnd, kCornerPreference, &kRound, sizeof(kRound));
    const COLORREF border = dark_theme ? RGB(66, 66, 66) : RGB(225, 223, 221);
    constexpr DWORD kBorderColor = 34;
    DwmSetWindowAttribute(hwnd, kBorderColor, &border, sizeof(border));
    const MARGINS margins{-1, -1, -1, -1};
    DwmExtendFrameIntoClientArea(hwnd, &margins);
  }

  // 创建 Composition 绘制表面、D2D 设备、字体和应用图标。
  // @since Beta v0.14.2
  void Initialize(HWND hwnd, UINT new_dpi) {
    if (window == hwnd && dpi == new_dpi) {
      UpdateMaterial(hwnd);
      return;
    }

    Reset();
    UpdateMaterial(hwnd);
    if (!apartment_initialized) {
      winrt::init_apartment(winrt::apartment_type::single_threaded);
      apartment_initialized = true;
    }
    if (!winrt::Windows::System::DispatcherQueue::GetForCurrentThread()) {
      const DispatcherQueueOptions options{
          sizeof(options), DQTYPE_THREAD_CURRENT, DQTAT_COM_STA};
      winrt::check_hresult(CreateDispatcherQueueController(
          options,
          reinterpret_cast<ABI::Windows::System::IDispatcherQueueController**>(
              winrt::put_abi(queue))));
    }

    dpi = new_dpi;
    compositor = Compositor();
    winrt::check_hresult(
        compositor.as<ABI::Windows::UI::Composition::Desktop::
                          ICompositorDesktopInterop>()
            ->CreateDesktopWindowTarget(
                hwnd, TRUE,
                reinterpret_cast<ABI::Windows::UI::Composition::Desktop::
                                     IDesktopWindowTarget**>(
                    winrt::put_abi(target))));

    const auto root = compositor.CreateContainerVisual();
    const float scale = static_cast<float>(dpi) / 96.0f;
    root.Scale({scale, scale, 1});
    const winrt::Windows::Foundation::Numerics::float2 size{kWidth, kHeight};
    root.Size(size);
    target.Root(root);

    const auto geometry = compositor.CreateRoundedRectangleGeometry();
    geometry.Size(size);
    geometry.CornerRadius({kRadius, kRadius});

    winrt::com_ptr<ID3D11Device> d3d;
    auto result = D3D11CreateDevice(
        nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION,
        d3d.put(), nullptr, nullptr);
    if (FAILED(result)) {
      result = D3D11CreateDevice(
          nullptr, D3D_DRIVER_TYPE_WARP, nullptr,
          D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION,
          d3d.put(), nullptr, nullptr);
    }
    winrt::check_hresult(result);

    winrt::com_ptr<ID2D1Device> d2d;
    winrt::check_hresult(
        D2D1CreateDevice(d3d.as<IDXGIDevice>().get(), nullptr, d2d.put()));
    CompositionGraphicsDevice graphics{nullptr};
    winrt::check_hresult(
        compositor.as<ABI::Windows::UI::Composition::ICompositorInterop>()
            ->CreateGraphicsDevice(
                d2d.get(),
                reinterpret_cast<ABI::Windows::UI::Composition::
                                     ICompositionGraphicsDevice**>(
                    winrt::put_abi(graphics))));
    surface = graphics.CreateDrawingSurface(
        {static_cast<float>(MulDiv(kWidth, static_cast<int>(dpi), 96)),
         static_cast<float>(MulDiv(kHeight, static_cast<int>(dpi), 96))},
        winrt::Windows::Graphics::DirectX::DirectXPixelFormat::
            B8G8R8A8UIntNormalized,
        winrt::Windows::Graphics::DirectX::DirectXAlphaMode::Premultiplied);

    const auto foreground = compositor.CreateSpriteVisual();
    foreground.Size(size);
    foreground.Brush(compositor.CreateSurfaceBrush(surface));
    foreground.Clip(compositor.CreateGeometricClip(geometry));
    root.Children().InsertAtTop(foreground);

    winrt::com_ptr<IDWriteFactory> fonts;
    winrt::check_hresult(DWriteCreateFactory(
        DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
        reinterpret_cast<::IUnknown**>(fonts.put())));
    const auto format = [&](const wchar_t* family, DWRITE_FONT_WEIGHT weight,
                            float font_size, bool centered) {
      winrt::com_ptr<IDWriteTextFormat> text;
      winrt::check_hresult(fonts->CreateTextFormat(
          family, nullptr, weight, DWRITE_FONT_STYLE_NORMAL,
          DWRITE_FONT_STRETCH_NORMAL, font_size, L"zh-CN", text.put()));
      text->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
      text->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
      if (centered) {
        text->SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
      }
      return text;
    };
    heading = format(L"Segoe UI Variable Text", DWRITE_FONT_WEIGHT_SEMI_BOLD,
                     14, false);
    version_label = format(L"Segoe UI Variable Text", DWRITE_FONT_WEIGHT_NORMAL,
                           11, false);
    row_label = format(L"Segoe UI Variable Text", DWRITE_FONT_WEIGHT_NORMAL,
                       13, false);
    footer_label = format(L"Segoe UI Variable Text", DWRITE_FONT_WEIGHT_NORMAL,
                          12, true);
    icon = format(L"Segoe Fluent Icons", DWRITE_FONT_WEIGHT_NORMAL, 20, true);

    // 从 PE 读取最大尺寸源图；只由 WIC 缩小一次，避免 LoadImage 放大小图。
    const int icon_size = MulDiv(32, static_cast<int>(dpi), 96);
    const auto app_icon = static_cast<HICON>(LoadImageW(
        GetModuleHandleW(nullptr), MAKEINTRESOURCEW(kAppIconResourceId),
        IMAGE_ICON, kAppIconSourceSize, kAppIconSourceSize, LR_DEFAULTCOLOR));
    if (app_icon) {
      try {
        winrt::com_ptr<IWICImagingFactory> factory;
        winrt::check_hresult(CoCreateInstance(
            CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER,
            IID_PPV_ARGS(factory.put())));
        winrt::com_ptr<IWICBitmap> bitmap;
        winrt::check_hresult(
            factory->CreateBitmapFromHICON(app_icon, bitmap.put()));
        winrt::com_ptr<IWICBitmapScaler> scaled;
        winrt::check_hresult(factory->CreateBitmapScaler(scaled.put()));
        winrt::check_hresult(scaled->Initialize(
            bitmap.get(), icon_size, icon_size,
            WICBitmapInterpolationModeHighQualityCubic));
        winrt::check_hresult(factory->CreateFormatConverter(icon_pixels.put()));
        winrt::check_hresult(icon_pixels->Initialize(
            scaled.get(), GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone, nullptr, 0,
            WICBitmapPaletteTypeCustom));
      } catch (const winrt::hresult_error& error) {
        icon_pixels = nullptr;
        OutputDebugStringW(error.message().c_str());
      }
      DestroyIcon(app_icon);
    }
    window = hwnd;
  }

  // 将 hover/pressed 状态绘制到 Composition 表面。
  // @since Beta v0.14.2
  void Draw(const bool (&hovered)[kButtonCount],
            const bool (&pressed)[kButtonCount]);
};

void TrayMenuRenderer::Impl::Draw(const bool (&hovered)[kButtonCount],
                                  const bool (&pressed)[kButtonCount]) {
  const auto painter = surface.as<
      ABI::Windows::UI::Composition::ICompositionDrawingSurfaceInterop>();
  winrt::com_ptr<ID2D1DeviceContext> dc;
  POINT offset{};
  winrt::check_hresult(painter->BeginDraw(
      nullptr, __uuidof(ID2D1DeviceContext), dc.put_void(), &offset));
  try {
    const float scale = static_cast<float>(dpi) / 96.0f;
    dc->SetDpi(96, 96);
    dc->SetTransform(D2D1::Matrix3x2F::Scale(scale, scale) *
                     D2D1::Matrix3x2F::Translation(
                         static_cast<float>(offset.x),
                         static_cast<float>(offset.y)));
    dc->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
    dc->Clear(D2D1::ColorF(0, 0.0f));

    winrt::com_ptr<ID2D1SolidColorBrush> brush;
    winrt::check_hresult(
        dc->CreateSolidColorBrush(D2D1::ColorF(0xffffff), brush.put()));
    const auto panel = D2D1::RoundedRect(
        D2D1::RectF(0, 0, kWidth, kHeight), kRadius, kRadius);
    if (!backdrop_enabled) {
      brush->SetColor(dark_theme ? D2D1::ColorF(0x202020)
                                 : D2D1::ColorF(0xfaf9f8));
      dc->FillRoundedRectangle(panel, brush.get());
    }

    // 标题、菜单列表与底部操作区使用独立叠色，保留系统材质的背景色调。
    const D2D1_COLOR_F header_tint =
        dark_theme ? D2D1::ColorF(0xffffff, 0.14f)
                   : D2D1::ColorF(0xffffff, 0.38f);
    const D2D1_COLOR_F list_tint =
        dark_theme ? D2D1::ColorF(0xffffff, 0.10f)
                   : D2D1::ColorF(0x000000, 0.045f);
    const D2D1_COLOR_F footer_tint =
        dark_theme ? D2D1::ColorF(0xffffff, 0.17f)
                   : D2D1::ColorF(0xffffff, 0.18f);
    const D2D1_COLOR_F separator =
        dark_theme ? D2D1::ColorF(0x000000, 0.24f)
                   : D2D1::ColorF(0x000000, 0.09f);
    const D2D1_COLOR_F edge_highlight =
        dark_theme ? D2D1::ColorF(0xffffff, 0.06f)
                   : D2D1::ColorF(0xffffff, 0.65f);
    brush->SetColor(header_tint);
    dc->FillRectangle(D2D1::RectF(0, 0, kWidth, kHeader), brush.get());
    brush->SetColor(list_tint);
    dc->FillRectangle(D2D1::RectF(0, kHeader, kWidth, kFooterTop), brush.get());
    brush->SetColor(footer_tint);
    dc->FillRectangle(
        D2D1::RectF(0, kFooterTop, kWidth, kHeight), brush.get());

    const D2D1_COLOR_F overlay =
        dark_theme ? D2D1::ColorF(0xffffff) : D2D1::ColorF(0x000000);
    // 对齐 WinUI SubtleButton 的背景与前景状态资源。
    const D2D1_COLOR_F subtle_hover =
        dark_theme ? D2D1::ColorF(0xffffff, 0x0f / 255.0f)
                   : D2D1::ColorF(0x000000, 0x09 / 255.0f);
    const D2D1_COLOR_F subtle_pressed =
        dark_theme ? D2D1::ColorF(0xffffff, 0x0a / 255.0f)
                   : D2D1::ColorF(0x000000, 0x06 / 255.0f);
    const D2D1_COLOR_F text_primary =
        dark_theme ? D2D1::ColorF(0xffffff)
                   : D2D1::ColorF(0x000000, 0xe4 / 255.0f);
    const D2D1_COLOR_F text_secondary =
        dark_theme ? D2D1::ColorF(0xffffff, 0xc5 / 255.0f)
                   : D2D1::ColorF(0x000000, 0x9e / 255.0f);
    const D2D1_COLOR_F text_disabled =
        dark_theme ? D2D1::ColorF(0xffffff, 0x5d / 255.0f)
                   : D2D1::ColorF(0x000000, 0x5c / 255.0f);
    const auto text = [&](const wchar_t* value, UINT32 length,
                          IDWriteTextFormat* format, D2D1_RECT_F bounds,
                          bool subdued = false, bool disabled = false) {
      brush->SetColor(disabled ? text_disabled : subdued ? text_secondary : text_primary);
      dc->DrawText(value, length, format, bounds, brush.get(),
                   D2D1_DRAW_TEXT_OPTIONS_CLIP);
    };

    if (icon_pixels && !icon_bitmap) {
      const auto properties = D2D1::BitmapProperties(
          D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED),
          96, 96);
      winrt::check_hresult(dc->CreateBitmapFromWicBitmap(
          icon_pixels.get(), &properties, icon_bitmap.put()));
    }
    if (!store_badge_pixels.empty() && !store_badge_bitmap) {
      const auto properties = D2D1::BitmapProperties(
          D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED),
          96, 96);
      winrt::check_hresult(dc->CreateBitmap(
          D2D1::SizeU(image_size, image_size), store_badge_pixels.data(),
          image_size * 4, &properties, store_badge_bitmap.put()));
    }
    const unsigned int image_stride = image_size * image_size * 4;
    for (size_t i = 0; i < menu_icon_bitmaps.size(); ++i) {
      if (menu_icon_bitmaps[i]) continue;
      const auto properties = D2D1::BitmapProperties(
          D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED),
          96, 96);
      winrt::check_hresult(dc->CreateBitmap(
          D2D1::SizeU(image_size, image_size),
          menu_icon_pixels.data() + i * image_stride,
          image_size * 4, &properties, menu_icon_bitmaps[i].put()));
    }
    if (icon_bitmap) {
      // 位图已是目标物理像素尺寸，绘制时不再插值，并将原点对齐像素。
      const float origin = MulDiv(12, static_cast<int>(dpi), 96) / scale;
      const auto pixels = icon_bitmap->GetPixelSize();
      dc->DrawBitmap(icon_bitmap.get(),
          D2D1::RectF(origin, origin, origin + pixels.width / scale,
                     origin + pixels.height / scale), 1.0f,
          D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR);
      if (store_badge_bitmap) {
        dc->DrawBitmap(store_badge_bitmap.get(), D2D1::RectF(32, 32, 48, 48),
                        1.0f, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
      }
    }
    const float text_left = icon_bitmap ? 56.0f : 12.0f;
    text(L"Teyvat Guide", 12, heading.get(),
         D2D1::RectF(text_left, 9, kWidth - 12, 29));
    text(version.c_str(), static_cast<UINT32>(version.size()), version_label.get(),
         D2D1::RectF(text_left, 29, kWidth - 12, 47), true);

    for (int i = 0; i < kButtonCount; ++i) {
      const auto* item = MenuItemAt(i);
      const auto bounds = ButtonRect(i);
      const bool enabled = IsEnabled(i, logged_in);
      const int state = !enabled ? 0 : pressed[i] ? 2 : hovered[i] ? 1 : 0;
      if (state) {
        brush->SetColor(state == 2 ? subtle_pressed : subtle_hover);
        const auto state_bounds = D2D1::RoundedRect(
            D2D1::RectF(bounds.left + 4, bounds.top + 4,
                         bounds.right - 4, bounds.bottom - 4),
            4, 4);
        dc->FillRoundedRectangle(state_bounds, brush.get());
      }
      if (i < kListItemCount) {
        if (item->image_index >= 0 &&
            static_cast<size_t>(item->image_index) < menu_icon_bitmaps.size()) {
          const float opacity = !enabled ? 0.36f : pressed[i] ? 0.77f : 1.0f;
          const auto image_bounds = D2D1::RectF(14, bounds.top + 8, 34, bounds.bottom - 8);
          const auto bitmap = menu_icon_bitmaps[item->image_index].get();
          if (item->action == 1) {
            winrt::com_ptr<ID2D1BitmapBrush> image_brush;
            winrt::check_hresult(dc->CreateBitmapBrush(bitmap, image_brush.put()));
            const auto size = bitmap->GetSize();
            image_brush->SetOpacity(opacity);
            image_brush->SetTransform(
                D2D1::Matrix3x2F::Scale(
                    (image_bounds.right - image_bounds.left) / size.width,
                    (image_bounds.bottom - image_bounds.top) / size.height) *
                D2D1::Matrix3x2F::Translation(image_bounds.left, image_bounds.top));
            dc->FillRoundedRectangle(D2D1::RoundedRect(image_bounds, 4, 4), image_brush.get());
          } else {
            dc->DrawBitmap(bitmap, image_bounds, opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
          }
        } else {
          text(&item->glyph, 1, icon.get(),
               D2D1::RectF(12, bounds.top, 36, bounds.bottom), pressed[i], !enabled);
        }
        text(item->label, static_cast<UINT32>(wcslen(item->label)), row_label.get(),
             D2D1::RectF(44, bounds.top, bounds.right - 12, bounds.bottom), pressed[i], !enabled);
      } else {
        text(&item->glyph, 1, icon.get(),
             D2D1::RectF(bounds.left, bounds.top + 8, bounds.right,
                         bounds.top + 32), pressed[i], !enabled);
        text(item->label, static_cast<UINT32>(wcslen(item->label)), footer_label.get(),
             D2D1::RectF(bounds.left, bounds.top + 36, bounds.right,
                         bounds.bottom - 8), pressed[i], !enabled);
      }
    }

    // 分区边缘以物理像素对齐，细暗线和下沿高光共同形成层次。
    const float pixel = 1.0f / scale;
    for (const float boundary : {static_cast<float>(kHeader),
                                 static_cast<float>(kFooterTop)}) {
      brush->SetColor(separator);
      dc->FillRectangle(D2D1::RectF(0, boundary - pixel, kWidth, boundary), brush.get());
      brush->SetColor(edge_highlight);
      dc->FillRectangle(D2D1::RectF(0, boundary, kWidth, boundary + pixel), brush.get());
    }

    brush->SetColor(D2D1::ColorF(overlay.r, overlay.g, overlay.b, 0.12f));
    for (int column = 1; column < kFooterItemCount; ++column) {
      const float divider_x = static_cast<float>(kWidth) * column / kFooterItemCount;
      dc->FillRectangle(D2D1::RectF(divider_x, kFooterTop + 8,
                                    divider_x + pixel, kHeight - 8),
                        brush.get());
    }

    const float inset = pixel / 2.0f;
    brush->SetColor(edge_highlight);
    dc->DrawRoundedRectangle(
        D2D1::RoundedRect(
            D2D1::RectF(inset, inset, kWidth - inset, kHeight - inset),
            kRadius - inset, kRadius - inset),
        brush.get(), pixel);
  } catch (...) {
    painter->EndDraw();
    throw;
  }
  winrt::check_hresult(painter->EndDraw());
}

// 创建托盘菜单渲染器。
// @since Beta v0.14.2
TrayMenuRenderer::TrayMenuRenderer() : impl_(std::make_unique<Impl>()) {}

// 销毁托盘菜单渲染器。
// @since Beta v0.14.2
TrayMenuRenderer::~TrayMenuRenderer() = default;

// 复制调用期间有效的应用信息，像素在 DPI 或 GPU 资源重建后仍可复用。
// @since Beta v0.14.2
void TrayMenuRenderer::SetAppInfo(const TrayMenuInfo& info) {
  impl_->version = info.version;
  impl_->logged_in = info.is_logged_in != 0;
  impl_->image_size = info.image_size;
  impl_->store_badge_bitmap = nullptr;
  impl_->store_badge_pixels.clear();
  const size_t image_stride = static_cast<size_t>(info.image_size) * info.image_size * 4;
  if (info.store_badge) {
    impl_->store_badge_pixels.assign(info.store_badge, info.store_badge + image_stride);
  }
  impl_->menu_icon_pixels.assign(info.menu_icons,
                                 info.menu_icons + image_stride * info.image_count);
  impl_->menu_icon_bitmaps.clear();
  impl_->menu_icon_bitmaps.resize(info.image_count);
}

// 重新应用系统材质。
// @since Beta v0.14.2
void TrayMenuRenderer::UpdateMaterial() {
  if (impl_->window) {
    impl_->UpdateMaterial(impl_->window);
  }
}

// 初始化失败时清理资源，让父窗口可以稍后重试。
// @since Beta v0.14.2
bool TrayMenuRenderer::Initialize(HWND window, UINT dpi) {
  try {
    impl_->Initialize(window, dpi);
    return true;
  } catch (const winrt::hresult_error& error) {
    OutputDebugStringW(error.message().c_str());
  } catch (...) {
    OutputDebugStringW(L"[tray] failed to initialize native menu renderer\n");
  }
  impl_->Reset();
  return false;
}

// 绘制失败时重置表面，避免保留不可用的 GPU 资源。
// @since Beta v0.14.2
bool TrayMenuRenderer::Draw(
    const bool (&hovered)[TrayMenuLayout::kButtonCount],
    const bool (&pressed)[TrayMenuLayout::kButtonCount]) {
  try {
    if (!impl_->window) {
      return false;
    }
    impl_->Draw(hovered, pressed);
    return true;
  } catch (const winrt::hresult_error& error) {
    OutputDebugStringW(error.message().c_str());
  } catch (...) {
    OutputDebugStringW(L"[tray] failed to draw native menu renderer\n");
  }
  impl_->Reset();
  return false;
}
