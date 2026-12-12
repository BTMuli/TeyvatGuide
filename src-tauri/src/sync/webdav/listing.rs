//! WebDAV 多状态目录响应与路径边界解析。
//! @since Beta v0.14.2

use super::snapshot::parse_snapshot_id;
use super::{DAV_NAMESPACE, MAX_DIRECTORY_RESPONSES, MAX_DIRECTORY_XML_DEPTH};
use percent_encoding::percent_decode_str;
use quick_xml::{
  XmlVersion,
  escape::unescape as unescape_xml,
  events::{BytesStart, Event},
  name::{QName, ResolveResult},
  reader::NsReader,
};
use std::{
  collections::BTreeMap,
  io::{BufRead, Cursor},
};
use url::Url;

/// 只读目录列表；entries 包含所有可分类的直接子项，directories 仅含集合目录。
/// @since Beta v0.14.2
pub(super) struct DirectoryListing {
  pub(super) entries: Vec<DirectoryEntry>,
  pub(super) directories: Vec<String>,
}

/// 一个已验证路径边界内的直接子项。
/// @since Beta v0.14.2
pub(super) struct DirectoryEntry {
  pub(super) name: String,
  pub(super) collection: bool,
  pub(super) selectable: bool,
  modified_at: Option<String>,
}

/// 一个直接响应的最小 DAV 事实集合。
/// @since Beta v0.14.2
struct ParsedDirectoryResponse {
  href: String,
  collection: bool,
  modified_at: Option<String>,
}

/// 一个成功 propstat 里的资源类型属性。
/// @since Beta v0.14.2
struct ParsedPropstat {
  collection: bool,
  modified_at: Option<String>,
}

/// 解析 WebDAV 多状态响应；只接受 DAV 命名空间和可证明的直接子项。
/// @since Beta v0.14.2
pub(super) fn parse_directory_listing(base: &Url, body: &[u8]) -> Result<DirectoryListing, ()> {
  let mut reader = NsReader::from_reader(Cursor::new(body));
  reader.config_mut().trim_text(false);
  reader.config_mut().check_end_names = true;
  reader.config_mut().check_comments = true;
  reader.resolver_mut().set_max_namespace_bindings(16);
  let mut buffer = Vec::new();
  let mut saw_root = false;
  let mut root_closed = false;
  let mut responses = Vec::new();

  loop {
    let event = reader.read_event_into(&mut buffer).map_err(|_| ())?;
    match event {
      Event::Decl(_) if !saw_root => {}
      Event::Eof if root_closed => break,
      Event::Text(text) if root_closed && text.as_ref().trim().is_empty() => {}
      Event::Comment(_) if root_closed => {}
      Event::Start(start) => {
        if root_closed {
          return Err(());
        }
        let local = dav_element_name(&reader, start.name())?;
        validate_element_attributes(&start)?;
        if !saw_root {
          if local != "multistatus" {
            return Err(());
          }
          saw_root = true;
        } else if local == "response" {
          if responses.len() >= MAX_DIRECTORY_RESPONSES {
            return Err(());
          }
          responses.push(parse_directory_response(&mut reader, start.into_owned(), &mut buffer)?);
        } else {
          return Err(());
        }
      }
      Event::End(end) => {
        if root_closed {
          return Err(());
        }
        let local = dav_element_name(&reader, end.name())?;
        if !saw_root || local != "multistatus" {
          return Err(());
        }
        root_closed = true;
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      Event::Decl(_) => return Err(()),
      Event::Eof => return Err(()),
      Event::Empty(_)
      | Event::Text(_)
      | Event::CData(_)
      | Event::PI(_)
      | Event::DocType(_)
      | Event::GeneralRef(_) => return Err(()),
    }
    buffer.clear();
  }
  if !saw_root || responses.is_empty() {
    return Err(());
  }

  let mut self_seen = false;
  let mut entries = BTreeMap::new();
  for response in responses {
    match resolve_listing_href(base, &response.href)? {
      ListingTarget::SelfDirectory => {
        if self_seen || !response.collection {
          return Err(());
        }
        self_seen = true;
      }
      ListingTarget::Child { name, selectable } => {
        if let Some(previous) =
          entries.insert(name, (response.collection, selectable, response.modified_at))
          && (previous.0, previous.1) != (response.collection, selectable)
        {
          return Err(());
        }
      }
    }
  }
  if !self_seen {
    return Err(());
  }
  let entries = entries
    .into_iter()
    .map(|(name, (collection, selectable, modified_at))| DirectoryEntry {
      name,
      collection,
      selectable,
      modified_at,
    })
    .collect::<Vec<_>>();
  let directories = entries
    .iter()
    .filter(|entry| entry.collection && entry.selectable)
    .map(|entry| entry.name.clone())
    .collect();
  Ok(DirectoryListing { entries, directories })
}

/// 读取一个 response，并要求 href 和唯一成功 propstat 均存在。
/// @since Beta v0.14.2
fn parse_directory_response<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<ParsedDirectoryResponse, ()> {
  let mut href = None;
  let mut propstat = None;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name())?;
        validate_element_attributes(&start)?;
        match local {
          "href" if href.is_none() => {
            href = Some(read_text_element(reader, "href", start.into_owned(), buffer)?);
          }
          "propstat" => {
            if let Some(parsed) = parse_propstat(reader, start.into_owned(), buffer)? {
              if propstat.is_some() {
                return Err(());
              }
              propstat = Some(parsed);
            }
          }
          _ => return Err(()),
        }
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "response" {
          return Err(());
        }
        let href = href.ok_or(())?;
        let propstat = propstat.ok_or(())?;
        return Ok(ParsedDirectoryResponse {
          href,
          collection: propstat.collection,
          modified_at: propstat.modified_at,
        });
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 读取 propstat 的 200 状态和 DAV resourcetype 属性。
/// @since Beta v0.14.2
fn parse_propstat<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<Option<ParsedPropstat>, ()> {
  let mut prop = None;
  let mut status = None;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name())?;
        validate_element_attributes(&start)?;
        match local {
          "prop" if prop.is_none() => {
            prop = Some(parse_prop(reader, start.into_owned(), buffer)?);
          }
          "status" if status.is_none() => {
            status = Some(read_text_element(reader, "status", start.into_owned(), buffer)?);
          }
          _ => return Err(()),
        }
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "propstat" {
          return Err(());
        }
        let status = status.ok_or(())?;
        let resource_type = prop.ok_or(())?;
        return Ok(if is_success_status(&status) { resource_type } else { None });
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 读取 DAV 属性，要求资源类型，修改时间仅用于排序，其余属性跳过。
/// @since Beta v0.14.2
fn parse_prop<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<Option<ParsedPropstat>, ()> {
  let mut modified_at = None;
  let mut resource_type_seen = false;
  let mut collection = false;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name()).ok();
        validate_element_attributes(&start)?;
        if local == Some("resourcetype") {
          if resource_type_seen {
            return Err(());
          }
          resource_type_seen = true;
          collection = parse_resource_type(reader, start.into_owned(), buffer)?;
        } else if local == Some("getlastmodified") {
          let raw = read_text_element(reader, "getlastmodified", start.into_owned(), buffer)?;
          modified_at = super::transport::normalize_modified_time(&raw);
        } else {
          skip_dav_element(reader, start.into_owned(), buffer)?;
        }
      }
      Event::Empty(empty) => {
        if dav_element_name(reader, empty.name()).ok() == Some("resourcetype") {
          if resource_type_seen {
            return Err(());
          }
          validate_element_attributes(&empty)?;
          resource_type_seen = true;
        } else {
          validate_element_attributes(&empty)?;
        }
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "prop" {
          return Err(());
        }
        return Ok(resource_type_seen.then_some(ParsedPropstat { collection, modified_at }));
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 识别空的或含 collection 的 DAV resourcetype。
/// @since Beta v0.14.2
fn parse_resource_type<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<bool, ()> {
  let mut collection = false;
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        let local = dav_element_name(reader, start.name())?;
        validate_element_attributes(&start)?;
        if local != "collection" || collection {
          return Err(());
        }
        collection = true;
        ensure_empty_element(reader, "collection", start.into_owned(), buffer)?;
      }
      Event::Empty(empty) => {
        if dav_element_name(reader, empty.name())? != "collection" || collection {
          return Err(());
        }
        validate_element_attributes(&empty)?;
        collection = true;
      }
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != "resourcetype" {
          return Err(());
        }
        return Ok(collection);
      }
      Event::Text(text) if text.as_ref().trim().is_empty() => {}
      Event::Comment(_) => {}
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 跳过任意 DAV 属性，同时继续验证命名空间、属性和 XML 嵌套。
/// @since Beta v0.14.2
fn skip_dav_element<R: BufRead>(
  reader: &mut NsReader<R>,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<(), ()> {
  let mut depth = 1usize;
  while depth > 0 {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Start(start) => {
        validate_element_attributes(&start)?;
        depth = depth.checked_add(1).ok_or(())?;
        if depth > MAX_DIRECTORY_XML_DEPTH {
          return Err(());
        }
      }
      Event::Empty(empty) => {
        validate_element_attributes(&empty)?;
      }
      Event::End(end) => {
        let _ = end;
        depth -= 1;
      }
      Event::Text(_) | Event::CData(_) | Event::Comment(_) => {}
      Event::GeneralRef(reference) => {
        decode_general_reference(reference.as_ref())?;
      }
      Event::Decl(_) | Event::PI(_) | Event::DocType(_) | Event::Eof => return Err(()),
    }
    buffer.clear();
  }
  Ok(())
}

/// 确保一个非空 Start 元素立即闭合且不含内容。
/// @since Beta v0.14.2
fn ensure_empty_element<R: BufRead>(
  reader: &mut NsReader<R>,
  expected: &str,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<(), ()> {
  match reader.read_event_into(buffer).map_err(|_| ())? {
    Event::End(end) if dav_element_name(reader, end.name())? == expected => Ok(()),
    _ => Err(()),
  }
}

/// 读取只允许文本、CDATA 和 XML 预定义/数字引用的元素内容。
/// @since Beta v0.14.2
fn read_text_element<R: BufRead>(
  reader: &mut NsReader<R>,
  expected: &str,
  _start: BytesStart<'static>,
  buffer: &mut Vec<u8>,
) -> Result<String, ()> {
  let mut text = String::new();
  loop {
    let event = reader.read_event_into(buffer).map_err(|_| ())?;
    match event {
      Event::Text(value) => text.push_str(unescape_xml(value.as_ref()).map_err(|_| ())?.as_ref()),
      Event::CData(value) => text.push_str(value.as_ref()),
      Event::GeneralRef(reference) => text.push_str(&decode_general_reference(reference.as_ref())?),
      Event::End(end) => {
        if dav_element_name(reader, end.name())? != expected {
          return Err(());
        }
        return Ok(text.trim().to_owned());
      }
      Event::Comment(_) => return Err(()),
      _ => return Err(()),
    }
    buffer.clear();
  }
}

/// 只允许 XML 预定义和数字字符引用，拒绝 DTD 自定义实体。
/// @since Beta v0.14.2
fn decode_general_reference(reference: &str) -> Result<String, ()> {
  let wrapped = format!("&{reference};");
  Ok(unescape_xml(&wrapped).map_err(|_| ())?.into_owned())
}

/// 检查元素命名空间必须是 DAV:，同时拒绝未知属性和外部命名空间声明。
/// @since Beta v0.14.2
fn dav_element_name<'a, R>(reader: &NsReader<R>, name: QName<'a>) -> Result<&'a str, ()> {
  let (namespace, local) = reader.resolver().resolve_element(name);
  if !matches!(namespace, ResolveResult::Bound(value) if value.into_inner() == DAV_NAMESPACE) {
    return Err(());
  }
  Ok(local.into_inner())
}

/// DAV PROPFIND 属性默认不需要任何业务属性；只接受 DAV: 或清空默认命名空间声明。
/// @since Beta v0.14.2
fn validate_element_attributes(start: &BytesStart<'_>) -> Result<(), ()> {
  for attribute in start.attributes() {
    let attribute = attribute.map_err(|_| ())?;
    if attribute.key.as_namespace_binding().is_none()
      && attribute.key.local_name().as_ref() == "base"
    {
      return Err(());
    }
    attribute.normalized_value(XmlVersion::Implicit1_0).map_err(|_| ())?;
  }
  Ok(())
}

/// WebDAV status 元素必须是 HTTP 200 成功 propstat。
/// @since Beta v0.14.2
fn is_success_status(status: &str) -> bool {
  let mut parts = status.split_whitespace();
  matches!((parts.next(), parts.next()), (Some(version), Some("200")) if version.starts_with("HTTP/"))
}

/// href 解析后的安全目标，只允许目标自身或一个直接子路径。
/// @since Beta v0.14.2
enum ListingTarget {
  SelfDirectory,
  Child { name: String, selectable: bool },
}

/// 验证 href 原始路径中的点段、编码分隔符及控制字符，再解析同源 URL。
/// @since Beta v0.14.2
fn resolve_listing_href(base: &Url, href: &str) -> Result<ListingTarget, ()> {
  if href.is_empty()
    || href.len() > 4096
    || href.bytes().any(|byte| byte.is_ascii_control())
    || href.starts_with("//")
    || href.contains('?')
    || href.contains('#')
  {
    return Err(());
  }
  validate_raw_href_segments(href)?;

  let mut base_directory = base.clone();
  if !base_directory.path().ends_with('/') {
    let path = format!("{}/", base_directory.path());
    base_directory.set_path(&path);
  }
  let resolved = if href.contains("://") {
    Url::parse(href).map_err(|_| ())?
  } else {
    base_directory.join(href).map_err(|_| ())?
  };
  if !resolved.username().is_empty()
    || resolved.password().is_some()
    || resolved.query().is_some()
    || resolved.fragment().is_some()
    || resolved.origin() != base.origin()
  {
    return Err(());
  }

  // Validate decoded segments, but authorize the exact serialized paths actually requested.
  decode_url_path_segments(base.path())?;
  let decoded = decode_url_path_segments(resolved.path())?;
  let base_path = base.path().trim_end_matches('/');
  let resolved_path = resolved.path().strip_suffix('/').unwrap_or(resolved.path());
  if resolved_path == base_path {
    return Ok(ListingTarget::SelfDirectory);
  }
  let prefix = format!("{base_path}/");
  let terminal = resolved_path.strip_prefix(&prefix).ok_or(())?;
  if terminal.is_empty() || terminal.contains('/') {
    return Err(());
  }
  let name = decoded.last().cloned().ok_or(())?;
  let selectable = encode_directory_name(&name) == terminal
    && name.trim_matches(|ch: char| ch.is_whitespace() || ch == '\u{feff}') == name
    && !name.contains(['?', '#']);
  Ok(ListingTarget::Child { name, selectable })
}

/// 在 Url::join 之前检查原始 href，防止标准化隐藏 dot-segment 或双重编码。
/// @since Beta v0.14.2
pub(super) fn validate_raw_href_segments(href: &str) -> Result<(), ()> {
  let path = if let Some(scheme_end) = href.find("://") {
    let authority_start = scheme_end + 3;
    let path_start = href[authority_start..].find('/').map(|index| authority_start + index);
    path_start.map(|index| &href[index..]).unwrap_or("")
  } else {
    href
  };
  for raw in path.split('/') {
    if raw.is_empty() {
      continue;
    }
    let decoded = decode_path_segment(raw)?;
    if decoded == "." || decoded == ".." {
      return Err(());
    }
  }
  Ok(())
}

/// 将 URL 路径按原始段解码一次，并拒绝空的内部段和危险字符。
/// @since Beta v0.14.2
fn decode_url_path_segments(path: &str) -> Result<Vec<String>, ()> {
  let mut segments = Vec::new();
  let trimmed = path.strip_prefix('/').ok_or(())?;
  let segment_count = trimmed.split('/').count();
  for (index, raw) in trimmed.split('/').enumerate() {
    if raw.is_empty() {
      if index + 1 == segment_count {
        continue;
      }
      return Err(());
    }
    segments.push(decode_path_segment(raw)?);
  }
  Ok(segments)
}

/// 只解码一层百分号编码，拒绝 slash/backslash、dot、控制字符和双编码危险序列。
/// @since Beta v0.14.2
fn decode_path_segment(raw: &str) -> Result<String, ()> {
  let bytes = raw.as_bytes();
  for (index, byte) in bytes.iter().enumerate() {
    if *byte == b'%'
      && (index + 2 >= bytes.len()
        || !bytes[index + 1].is_ascii_hexdigit()
        || !bytes[index + 2].is_ascii_hexdigit())
    {
      return Err(());
    }
  }
  let decoded = percent_decode_str(raw).decode_utf8().map_err(|_| ())?.into_owned();
  if decoded.is_empty()
    || decoded == "."
    || decoded == ".."
    || decoded.contains('/')
    || decoded.contains('\\')
    || decoded.contains(';')
    || decoded.chars().any(char::is_control)
  {
    return Err(());
  }
  if decoded
    .as_bytes()
    .windows(3)
    .any(|part| part[0] == b'%' && part[1].is_ascii_hexdigit() && part[2].is_ascii_hexdigit())
  {
    return Err(());
  }
  Ok(decoded)
}

/// 与目录输入的 encodeURIComponent 保持一致，只返回能准确重组的选择项。
/// @since Beta v0.14.2
fn encode_directory_name(name: &str) -> String {
  let mut encoded = String::new();
  for byte in name.bytes() {
    if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
      encoded.push(char::from(byte));
    } else {
      encoded.push_str(&format!("%{byte:02X}"));
    }
  }
  encoded
}

/// 目录解析已按文件名去重。优先显示当前快照，其余按清单修改时间倒序，同时间按 ID 排序。
/// @since Beta v0.14.2
pub(super) fn recognized_history_ids(
  entries: &[DirectoryEntry],
  current: Option<&str>,
) -> Vec<String> {
  let mut ids: Vec<_> = entries
    .iter()
    .filter(|entry| !entry.collection && entry.selectable)
    .filter_map(|entry| Some((history_id_from_name(&entry.name)?, entry.modified_at.as_deref())))
    .collect();
  ids.sort_unstable_by(|(a, ta), (b, tb)| {
    (Some(a.as_str()) != current)
      .cmp(&(Some(b.as_str()) != current))
      .then_with(|| tb.cmp(ta))
      .then_with(|| a.cmp(b))
  });
  ids.into_iter().map(|(id, _)| id).collect()
}

/// 仅识别固定前后缀和标准小写 UUIDv4 的历史清单名称。
/// @since Beta v0.14.2
fn history_id_from_name(name: &str) -> Option<String> {
  let id = name.strip_prefix("teyvatguide-sync-")?.strip_suffix(".manifest.json")?;
  parse_snapshot_id(id).map(|_| id.to_owned())
}
