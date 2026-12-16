//! Yae 相关处理
//! @since Beta v0.14.2
#![cfg(target_os = "windows")]

pub mod cmd_parse;
pub mod inject;
pub mod pt_ac;
pub mod pt_avatar;
pub mod pt_store;

use cmd_parse::{
  handle_packet_notify, handle_packet_tasks_write, handle_prop_list, handle_prop_notify,
  handle_prop_tasks_write, handle_rva_write,
};
use inject::{
  call_yaemain, close_process_handles, create_named_pipe, find_module_base, inject_dll,
  spawn_process,
};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use tauri::{AppHandle, Manager};
use windows_sys::Win32::Foundation::ERROR_PIPE_CONNECTED;
use windows_sys::Win32::System::Pipes::ConnectNamedPipe;

/// 读取 `nativeConfig.methodRva.chinese` 下指定键的 RVA 配置值。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `key`: 配置键。
///
/// # 返回
/// 配置值，缺失时返回 0。
fn read_rva(key: &str) -> i32 {
  let path = format!("nativeConfig.methodRva.chinese.{}", key);
  read_conf(&path)
}

/// 按点分路径从编译时嵌入的配置中读取整数值。
///
/// @since Beta v0.13.2
///
/// # 参数
/// - `path`: 点分隔的配置路径。
///
/// # 返回
/// 配置值，缺失时返回 0。
pub fn read_conf(path: &str) -> i32 {
  // 编译时嵌入 JSON 文件，值都是32位整数
  let data = include_str!(concat!("../../lib/", env!("YAE_CONF_FILE")));
  let json: Value = serde_json::from_str(data).expect("Invalid JSON");

  // 按 '.' 分割 key
  let mut current = &json;
  for key in path.split('.') {
    match current.get(key) {
      Some(value) => current = value,
      None => return 0, // 如果找不到 key，返回默认值 0
    }
  }
  current.as_i64().unwrap_or(0) as i32
}

/// 启动游戏并注入 Yae DLL，通过现有命名管道处理 DLL 通知。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `app_handle`: Tauri 应用句柄，用于解析 DLL 路径。
/// - `game_path`: 游戏可执行文件路径。
/// - `uid`: 当前用户标识，用于处理 DLL 通知。
/// - `ticket`: 可选的登录票据。
/// - `is_msix`: 是否使用 MSIX 文档目录中的 DLL。
///
/// # 返回
/// 成功启动注入流程时返回 `Ok(())`，路径、进程、注入或管道资源失败时返回可读错误。
#[tauri::command(async)]
pub fn call_yae_dll(
  app_handle: AppHandle,
  game_path: String,
  uid: String,
  ticket: Option<String>,
  is_msix: bool,
) -> Result<(), String> {
  let mut dll_path = app_handle
    .path()
    .resource_dir()
    .map_err(|error| format!("无法获取应用资源目录：{error}"))?
    .join("resources\\YaeAchievementLib.dll");
  if is_msix {
    dll_path = app_handle
      .path()
      .document_dir()
      .map_err(|error| format!("无法获取应用文档目录：{error}"))?
      .join("TeyvatGuide\\YaeAchievementLib.dll");
  }
  log::info!("Resolved DLL path: {}", dll_path.display());

  // 检测 dll 存在
  if !dll_path.exists() {
    let msg = format!("未检测到 DLL，路径: {}", dll_path.display());
    return Err(msg);
  }
  let dll_path_str = dll_path
    .to_str()
    .ok_or_else(|| format!("DLL 路径无法转换为 Windows 字符串：{}", dll_path.display()))?;

  // 0. 创建 YaeAchievementPipe 的 命名管道，获取句柄
  dbg!("开始启动 YaeAchievementPipe 命名管道");
  let raw_pipe_handle = create_named_pipe("YaeAchievementPipe")?;
  let pipe_handle = unsafe { OwnedHandle::from_raw_handle(raw_pipe_handle as RawHandle) };

  // 1. 启动游戏进程
  let pi = spawn_process(&game_path, ticket)?;
  dbg!("游戏进程启动完成");

  // 2. 注入 DLL
  if let Err(error) = inject_dll(&pi, dll_path_str) {
    close_process_handles(&pi);
    return Err(error);
  }
  dbg!("DLL 注入完成");

  // 3. 找到 DLL 基址
  let base = match find_module_base(pi.dwProcessId, "YaeAchievementLib.dll") {
    Some(base) => base,
    None => {
      close_process_handles(&pi);
      return Err("找不到已注入 DLL 的基址，请确认游戏进程仍在运行".to_string());
    }
  };
  dbg!("找到 DLL 基址: {:X}", base);

  // 4. 调用 YaeMain
  if let Err(error) = call_yaemain(&pi, base, dll_path_str) {
    close_process_handles(&pi);
    return Err(error);
  }
  dbg!("YaeMain 调用完成");

  // 客户端可能在 ConnectNamedPipe 之前就已连上，此时无需等待或重试。
  let connected =
    unsafe { ConnectNamedPipe(pipe_handle.as_raw_handle() as _, std::ptr::null_mut()) };
  if connected == 0 {
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
      close_process_handles(&pi);
      return Err(format!("连接 Yae 命名管道失败：{error}"));
    }
  }

  let mut file = File::from(pipe_handle);
  let reader_result =
    std::thread::Builder::new().name("yae-pipe-reader".to_string()).spawn(move || {
      if let Err(error) = read_notifications(&mut file, &app_handle, &uid) {
        log::error!("Yae 命名管道异常中断：{error}");
      }
    });
  if let Err(error) = reader_result {
    close_process_handles(&pi);
    return Err(format!("启动 YAE 命名管道读取线程失败：{error}"));
  }
  close_process_handles(&pi);
  Ok(())
}

/// 处理单次导入的管道通知，直到收到结束标记或读写失败。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 已连接的命名管道。
/// - `app`: 事件发送句柄。
/// - `uid`: 存档 UID。
///
/// # 返回
/// 管道读写结果。
fn read_notifications(file: &mut File, app: &AppHandle, uid: &str) -> std::io::Result<()> {
  let mut props = HashMap::new();
  let mut cmd = [0u8; 1];
  loop {
    file.read_exact(&mut cmd)?;
    match cmd[0] {
      0x03 => handle_prop_notify(file, &mut props).map_err(|error| {
        std::io::Error::new(error.kind(), format!("处理 0x03 玩家属性通知失败：{error}"))
      })?,
      0x04 => {
        handle_packet_notify(file, app, uid)?;
      }
      0xFA => handle_packet_tasks_write(file)?,
      0xFB => handle_prop_tasks_write(file)?,
      0xFD => handle_rva_write(file),
      0xFE => {}
      0xFF => {
        handle_prop_list(file, app, uid, &props);
        return Ok(());
      }
      _ => {}
    }
  }
}
