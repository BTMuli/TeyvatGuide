// Windows 原生托盘浮层与 Rust 的 C ABI 边界。
// @since Beta v0.14.2
#pragma once

// 每次 show 恰好回调一次：0 取消，1 启动游戏，2 显示窗口，3 退出应用。
// @since Beta v0.14.2
using TrayMenuCallback = void (*)(void* context, unsigned int action);

// 在 UI 线程显示菜单并接管回调 context，返回是否成功。
// @since Beta v0.14.2
extern "C" int teyvat_tray_menu_show(TrayMenuCallback callback, void* context);
// 在 UI 线程取消当前菜单。
// @since Beta v0.14.2
extern "C" void teyvat_tray_menu_hide();
// 在 UI 线程销毁原生菜单资源。
// @since Beta v0.14.2
extern "C" void teyvat_tray_menu_destroy();
