//! Yae 命令解析处理
//! @since Beta v0.14.2

use crate::yae::pt_ac::parse_achi_list;
use crate::yae::pt_avatar::parse_avatar_list;
use crate::yae::pt_store::parse_store_list;
use crate::yae::read_conf;
use crate::yae::read_rva;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use tauri::{AppHandle, Emitter};

const REQUIRED_PLAYER_PROPERTIES: [u32; 10] =
  [10015, 10016, 10025, 10042, 10022, 10023, 10026, 10053, 10043, 10058];

/// 从流中读取一个小端序 `u16`。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `r`: 可读取的输入流。
///
/// # 返回
/// 读取结果，成功返回小端解析后的数值。
fn read_u16_le<R: Read>(r: &mut R) -> std::io::Result<u16> {
  let mut buf = [0u8; 2];
  match r.read_exact(&mut buf) {
    Ok(_) => Ok(u16::from_le_bytes(buf)),
    Err(e) => Err(e),
  }
}

/// 从流中读取一个小端序 `u32`。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `r`: 可读取的输入流。
///
/// # 返回
/// 读取结果，成功返回小端解析后的数值。
fn read_u32_le<R: Read>(r: &mut R) -> std::io::Result<u32> {
  let mut buf = [0u8; 4];
  match r.read_exact(&mut buf) {
    Ok(_) => Ok(u32::from_le_bytes(buf)),
    Err(e) => Err(e),
  }
}

/// 从流中读取一个小端序 `f64`。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `r`: 可读取的输入流。
///
/// # 返回
/// 读取结果，成功返回小端解析后的数值。
fn read_f64_le<R: Read>(r: &mut R) -> std::io::Result<f64> {
  let mut buf = [0u8; 8];
  match r.read_exact(&mut buf) {
    Ok(_) => Ok(f64::from_le_bytes(buf)),
    Err(e) => Err(e),
  }
}

/// 从流中读取指定长度的字节。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `r`: 可读取的输入流。
/// - `len`: 要读取的字节数。
///
/// # 返回
/// 读取结果，成功返回字节向量。
fn read_exact_vec<R: Read>(r: &mut R, len: usize) -> std::io::Result<Vec<u8>> {
  let mut v = vec![0u8; len];
  match r.read_exact(&mut v) {
    Ok(_) => Ok(v),
    Err(e) => Err(e),
  }
}

/// 序列化并分发导入数据，发送失败时保留事件类型和错误信息。
///
/// @since Beta v0.14.2
///
/// # 返回
/// 数据是否已成功交给 Tauri 事件系统。
fn emit_yae_data(app: &AppHandle, uid: &str, kind: &str, data: &impl serde::Serialize) -> bool {
  let json = match serde_json::to_string(data) {
    Ok(json) => json,
    Err(error) => {
      log::error!("yae_read {kind} 序列化失败：{error}");
      return false;
    }
  };
  let payload = serde_json::json!({"type": kind, "data": json, "uid": uid});
  if let Err(error) = app.emit("yae_read", payload) {
    log::error!("yae_read {kind} 发送失败：{error}");
    return false;
  }
  true
}

/// 解析网络包并发送列表，记录各类型的解析结果。
///
/// @since Beta v0.14.2
///
/// # 返回
/// 成功发送的事件类型。
fn emit_packet<T: serde::Serialize, E: std::fmt::Display>(
  app: &AppHandle,
  uid: &str,
  kind: &'static str,
  result: Result<Vec<T>, E>,
) -> Option<&'static str> {
  match result {
    Ok(list) => emit_yae_data(app, uid, kind, &list).then_some(kind),
    Err(error) => {
      log::error!("Yae {kind} 解析失败：{error}");
      None
    }
  }
}

/// 读取完整网络包，按命令 ID 分发并向管道回写处理结果。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 命名管道文件句柄。
/// - `app`: Tauri 应用句柄。
/// - `uid`: 玩家 UID。
///
/// # 返回
/// 本次成功发送的事件类型，读取或回写失败时返回 I/O 错误。
pub fn handle_packet_notify(
  file: &mut File,
  app: &AppHandle,
  uid: &str,
) -> std::io::Result<Option<&'static str>> {
  let cmd_id = read_u16_le(file).map_err(|error| {
    std::io::Error::new(error.kind(), format!("读取 0x04 命令 ID 失败：{error}"))
  })?;
  let len = read_u32_le(file)
    .map_err(|error| std::io::Error::new(error.kind(), format!("读取 0x04 包长度失败：{error}")))?
    as usize;
  let data = read_exact_vec(file, len).map_err(|error| {
    std::io::Error::new(error.kind(), format!("读取 0x04 包体失败，预期 {len} 字节：{error}"))
  })?;
  let kind = if cmd_id != 0 && cmd_id == read_conf("nativeConfig.achievementCmdId") as u16 {
    emit_packet(app, uid, "achievement", parse_achi_list(&data))
  } else if cmd_id != 0 && cmd_id == read_conf("nativeConfig.storeCmdId") as u16 {
    emit_packet(app, uid, "store", parse_store_list(&data))
  } else if cmd_id != 0 && cmd_id == read_conf("nativeConfig.avatarCmdId") as u16 {
    emit_packet(app, uid, "avatar", parse_avatar_list(&data))
  } else {
    None
  };
  file.write_all(&[u8::from(kind.is_some())]).map_err(|error| {
    std::io::Error::new(error.kind(), format!("写入 0x04 处理结果失败：{error}"))
  })?;
  Ok(kind)
}

/// 记录玩家属性并回写确认。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 命名管道文件句柄。
/// - `prop_map`: 待更新的属性映射。
///
/// # 返回
/// 读取属性和回写确认的结果。
pub fn handle_prop_notify(
  file: &mut File,
  prop_map: &mut HashMap<u32, f64>,
) -> std::io::Result<()> {
  let prop_type = read_u32_le(file)?;
  let value = read_f64_le(file)?;
  prop_map.insert(prop_type, value);
  file.write_all(&[1])
}

/// 向 DLL 写入需要回传的网络包命令 ID 列表。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 命名管道文件句柄。
///
/// # 返回
/// I/O 写入结果。
pub fn handle_packet_tasks_write(file: &mut File) -> std::io::Result<()> {
  for key in ["achievementCmdId", "storeCmdId", "avatarCmdId"] {
    let cmd_id = read_conf(&format!("nativeConfig.{}", key)) as u32;
    if cmd_id == 0 {
      continue;
    }
    file.write_all(&cmd_id.to_le_bytes()).inspect_err(|error| {
      log::error!("Yae 0xFA 写入 {key} 失败：{error}");
    })?;
  }
  file.write_all(&u32::MAX.to_le_bytes()).inspect_err(|error| {
    log::error!("Yae 0xFA 写入任务结束标记失败：{error}");
  })
}

/// 向 DLL 写入需要回传的玩家属性类型列表。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 命名管道文件句柄。
///
/// # 返回
/// I/O 写入结果。
pub fn handle_prop_tasks_write(file: &mut File) -> std::io::Result<()> {
  for prop_type in REQUIRED_PLAYER_PROPERTIES {
    file.write_all(&prop_type.to_le_bytes()).inspect_err(|error| {
      log::error!("Yae 0xFB 写入属性 {prop_type} 失败：{error}");
    })?;
  }
  file.write_all(&u32::MAX.to_le_bytes()).inspect_err(|error| {
    log::error!("Yae 0xFB 写入属性任务结束标记失败：{error}");
  })
}

/// 向 DLL 写入配置的 RVA 偏移值。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 命名管道文件句柄。
pub fn handle_rva_write(file: &mut File) {
  let mut write_word = |bytes: [u8; 4]| {
    if let Err(error) = file.write_all(&bytes) {
      log::error!("Yae 0xFD 初始化配置写入失败：{error}");
    }
  };
  write_word(0x12345678_u32.to_le_bytes());
  for key in [
    "updateNormalProp",
    "newString",
    "findGameObject",
    "eventSystemUpdate",
    "simulatePointerClick",
    "toInt32",
    "tcpStatePtr",
    "sharedInfoPtr",
    "decompress",
  ] {
    write_word(read_rva(key).to_le_bytes());
  }
}

/// 汇总玩家属性为常用货币并向前端发送 `yae_read` 事件。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `file`: 命名管道文件句柄。
/// - `app_handle`: Tauri 应用句柄。
/// - `uid`: 玩家 UID。
/// - `prop_map`: 已收集的玩家属性映射。
pub fn handle_prop_list(
  file: &mut File,
  app_handle: &AppHandle,
  uid: &str,
  prop_map: &HashMap<u32, f64>,
) {
  if read_conf("nativeConfig.avatarCmdId") == 0 {
    emit_yae_data(app_handle, uid, "avatar", &serde_json::json!([]));
  }
  let mut new_data: HashMap<u32, f64> = HashMap::new();
  // 201 = 10015 - 10022 原石
  let v1 = prop_map.get(&10015).copied().unwrap_or(0.0);
  let v2 = prop_map.get(&10022).copied().unwrap_or(0.0);
  new_data.insert(201, v1 - v2);
  // 202 = 10016 - 10023 摩拉
  let v3 = prop_map.get(&10016).copied().unwrap_or(0.0);
  let v4 = prop_map.get(&10023).copied().unwrap_or(0.0);
  new_data.insert(202, v3 - v4);
  // 203 = 10025 - 10026 创世结晶
  let v5 = prop_map.get(&10025).copied().unwrap_or(0.0);
  let v6 = prop_map.get(&10026).copied().unwrap_or(0.0);
  new_data.insert(203, v5 - v6);
  // 204 = 10042 - 10043 洞天宝钱
  let v7 = prop_map.get(&10042).copied().unwrap_or(0.0);
  let v8 = prop_map.get(&10043).copied().unwrap_or(0.0);
  new_data.insert(204, v7 - v8);
  // 206 = 10053 玩具勋章
  let v9 = prop_map.get(&10053).copied().unwrap_or(0.0);
  new_data.insert(206, v9);
  // 207 = 10058 千音币
  let va = prop_map.get(&10058).copied().unwrap_or(0.0);
  new_data.insert(207, va);
  emit_yae_data(app_handle, uid, "prop", &new_data);
  if let Err(error) = file.write_all(&[1]) {
    log::error!("Yae 结束确认写入失败：{error}");
  }
}
