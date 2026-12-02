//! Yae 成就信息的 Protobuf 定义&解析
//! @since Beta v0.14.2
#![cfg(target_os = "windows")]

use crate::yae::read_conf;
use prost::DecodeError;
use prost::Message;
use prost::bytes::Buf;
use prost::encoding::{DecodeContext, WireType, decode_key, decode_varint, skip_field};
use serde::Serialize;
use std::collections::HashMap;
use std::io::Cursor;

#[allow(dead_code)]
#[derive(Clone, PartialEq, Message, Serialize)]
pub struct AchievementProtoFieldInfo {
  #[prost(uint32, tag = "1")]
  pub id: u32,

  #[prost(uint32, tag = "2")]
  pub status: u32,

  #[prost(uint32, tag = "3")]
  pub total_progress: u32,

  #[prost(uint32, tag = "4")]
  pub current_progress: u32,

  #[prost(uint32, tag = "5")]
  pub finish_timestamp: u32,
}

#[allow(dead_code)]
#[derive(Clone, PartialEq, Message, Serialize)]
pub struct AchievementItem {
  #[prost(uint32, tag = "1")]
  pub pre: u32,

  #[prost(uint32, tag = "2")]
  pub group: u32,

  #[prost(string, tag = "3")]
  pub name: String,

  #[prost(string, tag = "4")]
  pub description: String,
}

#[allow(dead_code)]
#[derive(Clone, PartialEq, Message, Serialize)]
pub struct MethodRvaConfig {
  #[prost(uint32, tag = "1")]
  pub do_cmd: u32,

  #[prost(uint32, tag = "3")]
  pub update_normal_prop: u32,

  #[prost(uint32, tag = "4")]
  pub new_string: u32,

  #[prost(uint32, tag = "5")]
  pub find_game_object: u32,

  #[prost(uint32, tag = "6")]
  pub event_system_update: u32,

  #[prost(uint32, tag = "7")]
  pub simulate_pointer_click: u32,

  #[prost(uint32, tag = "8")]
  pub to_int32: u32,

  #[prost(uint32, tag = "9")]
  pub tcp_state_ptr: u32,

  #[prost(uint32, tag = "10")]
  pub shared_info_ptr: u32,

  #[prost(uint32, tag = "11")]
  pub decompress: u32,
}

#[allow(dead_code)]
#[derive(Clone, PartialEq, Message, Serialize)]
pub struct NativeLibConfig {
  #[prost(uint32, tag = "1")]
  pub store_cmd_id: u32,

  #[prost(uint32, tag = "2")]
  pub achievement_cmd_id: u32,

  #[prost(map = "uint32, message", tag = "10")]
  pub method_rva: HashMap<u32, MethodRvaConfig>,
}

#[allow(dead_code)]
#[derive(Clone, PartialEq, Message, Serialize)]
pub struct AchievementInfo {
  #[prost(string, tag = "1")]
  pub version: String,

  #[prost(map = "uint32, string", tag = "2")]
  pub group: HashMap<u32, String>,

  #[prost(map = "uint32, message", tag = "3")]
  pub items: HashMap<u32, AchievementItem>,

  #[prost(message, tag = "4")]
  pub pb_info: Option<AchievementProtoFieldInfo>,

  #[prost(message, tag = "5")]
  pub native_config: Option<NativeLibConfig>,
}

#[derive(Debug, Default, Serialize)]
pub struct UiafAchiItem {
  pub id: u32,
  pub current: u32,
  pub timestamp: u32,
  pub status: u32,
}

/// 从 Yae 导出的成就字节流解析出成就列表。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `bytes`: 成就信息的原始字节。
///
/// # 返回
/// - `Ok(Vec<UiafAchiItem>)`: 过滤掉 `status` 为 0 后的成就条目。
/// - `Err(DecodeError)`: Protobuf 解码失败。
pub fn parse_achi_list(bytes: &[u8]) -> Result<Vec<UiafAchiItem>, DecodeError> {
  let id = read_conf("id") as u32;
  let status = read_conf("status") as u32;
  let total_progress = read_conf("totalProgress") as u32;
  let current = read_conf("currentProgress") as u32;
  let timestamp = read_conf("finishTimestamp") as u32;
  let mut cursor = Cursor::new(bytes);
  let mut dicts: Vec<HashMap<u32, u32>> = Vec::new();
  let mut entry_errors = 0;

  while cursor.remaining() > 0 {
    let (tag, wire_type) = decode_key(&mut cursor)?;
    if wire_type != WireType::LengthDelimited {
      skip_field(wire_type, tag, &mut cursor, DecodeContext::default())?;
      continue;
    }

    let mut entry = Vec::new();
    prost::encoding::bytes::merge(wire_type, &mut entry, &mut cursor, DecodeContext::default())?;

    match parse_achievement_entry(&entry, id, status, total_progress, current, timestamp) {
      Ok(Some(dict)) => dicts.push(dict),
      Ok(None) => {}
      Err(_error) if entry_errors == 0 => {
        // 奖励 ID 列表并非子消息，按上游约定最多容忍一次候选解码失败。
        entry_errors += 1;
      }
      Err(error) => return Err(error),
    }
  }

  let achievements = dicts
    .into_iter()
    .map(|d| UiafAchiItem {
      id: d.get(&id).copied().unwrap_or(0),
      status: d.get(&status).copied().unwrap_or(0),
      current: d.get(&current).copied().unwrap_or(0),
      timestamp: d.get(&timestamp).copied().unwrap_or(0),
    })
    .filter(|a| a.status != 0)
    .collect();

  Ok(achievements)
}

/// 解析单个动态字段映射，跳过未知字段和非 varint 字段。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `bytes`: 单个顶层 length-delimited 字段的内容。
/// - `id`: 成就 ID 字段编号。
/// - `status`: 成就状态字段编号。
/// - `total_progress`: 成就目标进度字段编号。
/// - `current`: 当前进度字段编号。
/// - `timestamp`: 完成时间字段编号。
///
/// # 返回
/// 同时包含 ID、状态和目标进度字段时返回字段映射，否则返回 `None`。
fn parse_achievement_entry(
  bytes: &[u8],
  id: u32,
  status: u32,
  total_progress: u32,
  current: u32,
  timestamp: u32,
) -> Result<Option<HashMap<u32, u32>>, DecodeError> {
  let valid_fields = [id, status, total_progress, current, timestamp];
  let mut cursor = Cursor::new(bytes);
  let mut dict = HashMap::new();
  while cursor.remaining() > 0 {
    let (field, wire_type) = decode_key(&mut cursor)?;
    if wire_type != WireType::Varint || !valid_fields.contains(&field) {
      skip_field(wire_type, field, &mut cursor, DecodeContext::default())?;
      continue;
    }
    dict.insert(field, decode_varint(&mut cursor)? as u32);
  }
  if dict.contains_key(&id) && dict.contains_key(&status) && dict.contains_key(&total_progress) {
    Ok(Some(dict))
  } else {
    Ok(None)
  }
}
