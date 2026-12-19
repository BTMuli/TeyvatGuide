// 补齐 MSIX 主窗口任务栏图标，修复部署生成的桌面快捷方式图标。
// @since Beta v0.14.4
#include <windows.h>
#include <appmodel.h>
#include <propkey.h>
#include <shlobj.h>
#include <wrl/client.h>

#include <string>

namespace {
using Microsoft::WRL::ComPtr;

// 仅允许修改属于当前应用、启动目标和图标均为当前 EXE 的旧版默认入口。
// @since Beta v0.14.4
HRESULT CheckDefaultShortcut(const ComPtr<IShellLinkW>& link, const wchar_t* appId,
                             const wchar_t* executable) {
  ComPtr<IPropertyStore> properties;
  HRESULT hr = link.As(&properties);
  if (FAILED(hr)) return hr;
  PROPVARIANT id{};
  if (FAILED(hr = properties->GetValue(PKEY_AppUserModel_ID, &id))) return hr;
  const bool matches = id.vt == VT_LPWSTR && id.pwszVal && wcscmp(id.pwszVal, appId) == 0;
  PropVariantClear(&id);
  if (!matches) return S_FALSE;

  wchar_t target[MAX_PATH]{};
  hr = link->GetPath(target, MAX_PATH, nullptr, SLGP_RAWPATH);
  if (hr != S_OK) return hr;
  if (_wcsicmp(target, executable) != 0) return S_FALSE;

  wchar_t icon[MAX_PATH]{};
  int index = 0;
  hr = link->GetIconLocation(icon, MAX_PATH, &index);
  if (hr != S_OK) return hr;
  return index == 0 && _wcsicmp(icon, executable) == 0 ? S_OK : S_FALSE;
}

// 只处理绑定当前应用、目标和图标均为本程序的默认入口。缺失或自定义时不写入。
// @since Beta v0.14.4
HRESULT RepairShortcut(const wchar_t* path, const wchar_t* appId, const wchar_t* executable) {
  const DWORD attributes = GetFileAttributesW(path);
  constexpr DWORD skip =
      FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_READONLY;
  if (attributes == INVALID_FILE_ATTRIBUTES || (attributes & skip)) {
    return S_FALSE;
  }

  ComPtr<IShellLinkW> link;
  HRESULT hr = CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&link));
  if (FAILED(hr)) return hr;
  ComPtr<IPersistFile> file;
  if (FAILED(hr = link.As(&file))) return hr;
  if (FAILED(hr = file->Load(path, STGM_READ))) return hr;

  hr = CheckDefaultShortcut(link, appId, executable);
  if (hr != S_OK) return hr;

  // desktop7 的 ms-resource 图标引用可以解析出路径，但 Shell 仍可能返回白纸。
  // 清除图标覆盖后由 Shell 使用目标 EXE 的内嵌图标，后续启动不再重复保存。
  if (FAILED(hr = link->SetIconLocation(L"", 0))) return hr;
  if (FAILED(hr = file->Save(nullptr, TRUE))) return hr;
  SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, path, nullptr);
  return S_OK;
}
}  // namespace

// Tao 分别设置窗口小图标和任务栏大图标。后者缺失时，使用 Tauri 内嵌的共享图标。
// @since Beta v0.14.4
extern "C" void teyvat_ensure_taskbar_icon(HWND window, WORD resourceId) noexcept {
  if (!window || SendMessageW(window, WM_GETICON, ICON_BIG, 0) ||
      GetClassLongPtrW(window, GCLP_HICON)) {
    return;
  }
  HINSTANCE module = GetModuleHandleW(nullptr);
  if (!module) return;
  // 使用 tauri-build 的资源编号，LoadIconW 的共享句柄由系统管理。
  HICON icon = LoadIconW(module, MAKEINTRESOURCEW(resourceId));
  if (icon) SendMessageW(window, WM_SETICON, ICON_BIG, reinterpret_cast<LPARAM>(icon));
}

// 在独立工作线程中运行。普通安装版没有包应用标识，直接跳过。
// @since Beta v0.14.4
extern "C" HRESULT teyvat_repair_shortcut_icon() noexcept {
  wchar_t appId[APPLICATION_USER_MODEL_ID_MAX_LENGTH + 1]{};
  UINT32 length = ARRAYSIZE(appId);
  if (GetCurrentApplicationUserModelId(&length, appId) != ERROR_SUCCESS) return S_FALSE;
  wchar_t executable[MAX_PATH]{};
  const DWORD count = GetModuleFileNameW(nullptr, executable, MAX_PATH);
  if (count == 0 || count >= MAX_PATH) return S_FALSE;

  HRESULT hr = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
  if (FAILED(hr)) return hr;
  PWSTR desktop = nullptr;
  hr = SHGetKnownFolderPath(FOLDERID_Desktop, KF_FLAG_DONT_VERIFY, nullptr, &desktop);
  if (SUCCEEDED(hr)) {
    try {
      const std::wstring path = std::wstring(desktop) + L"\\TeyvatGuide.lnk";
      hr = RepairShortcut(path.c_str(), appId, executable);
    } catch (...) {
      hr = E_FAIL;
    }
  }
  CoTaskMemFree(desktop);
  CoUninitialize();
  return hr;
}
