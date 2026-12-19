// 构建文件
// @since Beta v0.14.4

use std::{env, path::Path};
use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

/// 生成同步权限，并构建 Windows HDiffPatch 与桌面集成模块。
///
/// @since Beta v0.14.4
fn main() {
  let record_sync = InlinedPlugin::new()
    .commands(&[
      "publish",
      "check_publish",
      "test_connection",
      "list_directories",
      "scan_directory",
      "snapshot_summaries",
      "pull",
      "credential_status",
      "save_credential",
      "forget_credential",
      "begin_credential_session",
      "end_credential_session",
    ])
    .default_permission(DefaultPermissionRule::AllowAllCommands);
  let attributes = Attributes::new().plugin("record-sync", record_sync);
  tauri_build::try_build(attributes).expect("Tauri 构建配置无效");
  match env::var("CARGO_CFG_TARGET_OS").as_deref() {
    Ok("windows") => {
      println!("cargo:rerun-if-changed=lib");
      let conf_file =
        if Path::new("lib/conf.json").is_file() { "conf.json" } else { "conf_dev.json" };
      println!("cargo:rustc-env=YAE_CONF_FILE={conf_file}");
      compile_hpatch();
      compile_windows_shell();
    }
    _ => {}
  }
}

/// 编译 Windows 快捷方式修复与 Composition 托盘浮层。
///
/// @since Beta v0.14.4
fn compile_windows_shell() {
  println!("cargo:rerun-if-changed=native/windows_icons.cpp");
  println!("cargo:rerun-if-changed=native/tray");
  cc::Build::new()
    .cpp(true)
    .std("c++20")
    .define("UNICODE", None)
    .define("_UNICODE", None)
    .define("NOMINMAX", None)
    .flag_if_supported("/EHsc")
    .flag_if_supported("/utf-8")
    .file("native/windows_icons.cpp")
    .file("native/tray/tray_menu.cpp")
    .file("native/tray/tray_menu_renderer.cpp")
    .compile("teyvat_windows_shell");
  for library in [
    "advapi32",
    "comctl32",
    "CoreMessaging",
    "d2d1",
    "d3d11",
    "dwrite",
    "dwmapi",
    "dxgi",
    "dxguid",
    "ole32",
    "shell32",
    "shcore",
    "user32",
    "uuid",
    "windowsapp",
    "windowscodecs",
  ] {
    println!("cargo:rustc-link-lib={library}");
  }
}

/// 使用 cc 编译本地 HDiffPatch C++ 源文件。
///
/// @since Beta v0.9.1
fn compile_hpatch() {
  println!("cargo:rerun-if-changed=native/hpatch/hpatch.cpp");
  println!("cargo:rerun-if-changed=native/hpatch/teyvat_hpatch.cpp");
  println!("cargo:rerun-if-changed=native/hpatch/teyvat_hpatch.h");
  let include = std::env::var("DEP_ZSTD_INCLUDE").expect("zstd-sys 未导出 include 路径");
  let mut build = cc::Build::new();
  build.cpp(true).file("native/hpatch/teyvat_hpatch.cpp").include("native/hpatch").warnings(false);
  for path in include.split(';') {
    if !path.is_empty() {
      build.include(path);
    }
  }
  if std::env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() == Some("msvc") {
    build.flag("/EHsc");
  }
  build.compile("teyvat_hpatch");
}
