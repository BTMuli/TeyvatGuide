// Windows 原生托盘浮层与 Rust 的 C ABI 边界。
// @since Beta v0.14.2
#pragma once

// 每次 show 恰好回调一次：0 取消，1 启动游戏，2 显示窗口，3 退出，4 便笺，5 战绩。
// @since Beta v0.14.2
using TrayMenuCallback = void (*)(void* context, unsigned int action);

// Rust 调用期间有效的版本、登录状态和图像；图像均为 image_size² 个预乘 BGRA 像素。
// menu_icons 按图片索引连续存放 image_count 张图，store_badge 可为空。
// @since Beta v0.14.2
struct TrayMenuInfo {
  const wchar_t* version;
  const unsigned char* store_badge;
  const unsigned char* menu_icons;
  unsigned int image_size;
  unsigned int image_count;
  unsigned int is_logged_in;
};

// 在 UI 线程同步复制应用信息，接管 context 并显示菜单。
// @since Beta v0.14.2
extern "C" int teyvat_tray_menu_show(TrayMenuCallback callback, void* context,
                                    const TrayMenuInfo* info);
// 在 UI 线程取消当前菜单。
// @since Beta v0.14.2
extern "C" void teyvat_tray_menu_hide();
// 在 UI 线程销毁原生菜单资源。
// @since Beta v0.14.2
extern "C" void teyvat_tray_menu_destroy();
