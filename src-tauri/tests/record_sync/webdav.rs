//! WebDAV 传输与发布单元回归；通过 cfg(test) 挂载于 sync::webdav::tests。
//! @since Beta v0.14.2

use super::*;
use std::{
  collections::HashMap,
  io::{Read, Write},
  net::{SocketAddr, TcpListener, TcpStream},
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
  },
  thread::{self, JoinHandle},
};

/// 测试沿用只返回内容的入口，生产拉取同时保留同次读取的来源。
///
/// @since Beta v0.14.2
pub(crate) async fn download_snapshot(
  address: &str,
  username: String,
  password: String,
  use_proxy: bool,
  unsafe_http: bool,
  snapshot_id: Option<String>,
) -> Result<String, String> {
  download_snapshot_with_source(
    address,
    username,
    password,
    use_proxy,
    unsafe_http,
    snapshot_id,
    false,
  )
  .await
  .map(|downloaded| downloaded.snapshot)
}

/// 明确采用的来源必须同时绑定实际 ID 与原内容摘要。
/// @since Beta v0.14.2
#[test]
fn snapshot_source_requires_same_id_and_content() {
  let source = SnapshotSource {
    snapshot_id: "11111111-1111-4111-8111-111111111111".into(),
    sha256: digest(b"original"),
  };
  assert!(source.matches(&source.snapshot_id, &source.sha256));
  assert!(!source.matches("22222222-2222-4222-8222-222222222222", &source.sha256));
  assert!(!source.matches(&source.snapshot_id, &digest(b"changed")));
}

/// 最新指针变化不改变已查看的来源；同 ID 历史内容变化必须被原摘要识别。
/// @since Beta v0.14.2
#[test]
fn downloaded_source_stays_bound_when_current_or_history_changes() {
  let server = FakeServer::new();
  let original = transport_fixture("original");
  let id = upload_outcome(&server, &original).unwrap().snapshot_id;
  let first = run(download_snapshot_with_source(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    None,
    false,
  ))
  .unwrap();
  assert_eq!(first.snapshot, original);
  assert!(first.source.matches(&id, &digest(original.as_bytes())));
  let latest = upload_outcome(&server, &transport_fixture("new current")).unwrap();
  assert_ne!(latest.snapshot_id, id);
  let historical = run(download_snapshot_with_source(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    Some(id.clone()),
    false,
  ))
  .unwrap();
  assert_eq!(historical.snapshot, original);
  assert!(historical.source.matches(&first.source.snapshot_id, &first.source.sha256));
  let changed = transport_fixture("changed history");
  {
    let uuid = Uuid::parse_str(&id).unwrap();
    let metadata = SnapshotMetadata {
      format_version: MANIFEST_FORMAT_VERSION,
      snapshot_id: id.clone(),
      snapshot_file: snapshot_filename(uuid),
      byte_length: changed.len() as u64,
      sha256: digest(changed.as_bytes()),
    };
    let mut state = server.state.lock().unwrap();
    state.objects.get_mut(&metadata.snapshot_file).unwrap().bytes = changed.as_bytes().to_vec();
    state.objects.get_mut(&manifest_filename(uuid)).unwrap().bytes =
      serde_json::to_vec(&metadata).unwrap();
  }
  let rewritten = run(download_snapshot_with_source(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    Some(id),
    false,
  ))
  .unwrap();
  assert_eq!(rewritten.snapshot, changed);
  assert!(!rewritten.source.matches(&first.source.snapshot_id, &first.source.sha256));
}

/// 仅用于回环测试服务器的内存对象。
///
/// @since Beta v0.14.2
#[derive(Clone)]
struct Object {
  bytes: Vec<u8>,
  revision: u64,
}

/// current 写入时模拟连接在不同持久化阶段断开。
///
/// @since Beta v0.14.2
#[derive(Clone, Copy)]
enum Disconnect {
  BeforeWrite,
  AfterCommit,
  AfterTruncate,
}

/// 回环服务可使用长度头、连接结束或分块对响应定界。
///
/// @since Beta v0.14.2
#[derive(Clone, Copy, Default)]
enum ResponseFraming {
  #[default]
  ContentLength,
  CloseDelimited,
  Chunked,
}

/// 只对指定的条件 PUT 返回合成错误，不影响其他读写路径。
///
/// @since Beta v0.14.2
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PutTarget {
  Current,
  DuplicateNoneMatch,
  StaleIfMatch,
  CorrectIfMatch,
}

/// 本地合成 WebDAV 状态；不访问用户数据或外部服务。
///
/// @since Beta v0.14.2
#[derive(Default)]
struct ServerState {
  objects: HashMap<String, Object>,
  next_revision: u64,
  directory_status: Option<u16>,
  children_status: Option<u16>,
  directory_body: Option<Vec<u8>>,
  disconnect_current_get: bool,
  get_status_override: Option<(String, u16)>,
  requests: Vec<(String, String)>,
  saw_authenticated_directory_probe: bool,
  ignore_conditions: bool,
  conditional_puts: usize,
  omit_etag: bool,
  weak_etag: bool,
  weak_after_put: bool,
  slow_current_reread: bool,
  change_weak_body: bool,
  damage_snapshot_write: bool,
  existing_manifest: bool,
  race_pointer: bool,
  fail_snapshot_put: bool,
  damage_manifest_write: bool,
  disconnect_pointer: Option<Disconnect>,
  disconnect_readback: bool,
  put_status_override: Option<(PutTarget, u16)>,
  current_framing: ResponseFraming,
  status_override: Option<u16>,
  request_count: usize,
  saw_basic_auth: bool,
}

/// 使用回环端口运行的最小合成 HTTP 服务。
///
/// @since Beta v0.14.2
struct FakeServer {
  address: SocketAddr,
  state: Arc<Mutex<ServerState>>,
  stop: Arc<AtomicBool>,
  thread: Option<JoinHandle<()>>,
}

impl FakeServer {
  /// 启动一个仅监听本机回环地址的服务。
  ///
  /// @since Beta v0.14.2
  fn new() -> Self {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let state = Arc::new(Mutex::new(ServerState::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let thread_state = Arc::clone(&state);
    let thread_stop = Arc::clone(&stop);
    let thread = thread::spawn(move || {
      while let Ok((stream, _)) = listener.accept() {
        if thread_stop.load(Ordering::SeqCst) {
          break;
        }
        handle_connection(stream, &thread_state);
      }
    });
    Self { address, state, stop, thread: Some(thread) }
  }

  /// 返回临时服务上的测试目录地址。
  ///
  /// @since Beta v0.14.2
  fn url(&self) -> String {
    format!("http://{}/dav/", self.address)
  }
}

impl Drop for FakeServer {
  /// 唤醒并关闭测试服务线程。
  ///
  /// @since Beta v0.14.2
  fn drop(&mut self) {
    self.stop.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(self.address);
    if let Some(thread) = self.thread.take() {
      thread.join().unwrap();
    }
  }
}

/// 为合成对象生成强 ETag。
///
/// @since Beta v0.14.2
fn object_etag(object: &Object) -> String {
  format!("\"revision-{}\"", object.revision)
}

/// 处理合成的 GET、PROPFIND 和条件 PUT；所有远程内容均为测试数据。
///
/// @since Beta v0.14.2
fn handle_connection(mut stream: TcpStream, state: &Arc<Mutex<ServerState>>) {
  stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
  let mut received = Vec::new();
  let mut buffer = [0u8; 8192];
  let header_end = loop {
    let count = match stream.read(&mut buffer) {
      Ok(0) | Err(_) => return,
      Ok(count) => count,
    };
    received.extend_from_slice(&buffer[..count]);
    if let Some(index) = received.windows(4).position(|part| part == b"\r\n\r\n") {
      break index + 4;
    }
    if received.len() > 64 * 1024 {
      return;
    }
  };
  let text = String::from_utf8_lossy(&received[..header_end]);
  let mut lines = text.split("\r\n");
  let mut request_line = lines.next().unwrap().split_whitespace();
  let method = request_line.next().unwrap_or("").to_string();
  let path = request_line.next().unwrap_or("").to_string();
  let name = path.rsplit('/').next().unwrap_or("").to_string();
  let mut headers = HashMap::new();
  for line in lines {
    if let Some((name, value)) = line.split_once(':') {
      headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
    }
  }
  let body_length =
    headers.get("content-length").and_then(|value| value.parse::<usize>().ok()).unwrap_or(0);
  while received.len() - header_end < body_length {
    let count = match stream.read(&mut buffer) {
      Ok(0) | Err(_) => return,
      Ok(count) => count,
    };
    received.extend_from_slice(&buffer[..count]);
  }
  let mut body = received[header_end..header_end + body_length].to_vec();
  let (status, output, etag) = {
    let mut state = state.lock().unwrap();
    state.request_count += 1;
    let just_written = state.requests.last().is_some_and(|(m, p)| m == "PUT" && p == &path);
    state.requests.push((method.clone(), path));
    let has_test_auth =
      headers.get("authorization").is_some_and(|value| value == "Basic dXNlcjpzZWNyZXQ=");
    state.saw_basic_auth |= has_test_auth;
    if let Some(status) = state.status_override {
      (status, b"private-response-user-secret".to_vec(), None)
    } else if method == "PROPFIND" {
      state.saw_authenticated_directory_probe |=
        has_test_auth && headers.get("depth").is_some_and(|value| value == "0");
      let status =
        state.directory_status.unwrap_or(if state.directory_body.is_some() { 207 } else { 405 });
      let status = if headers.get("depth").is_some_and(|value| value == "1") {
        state.children_status.unwrap_or(status)
      } else {
        status
      };
      let output =
        state.directory_body.clone().unwrap_or_else(|| b"private-response-user-secret".to_vec());
      (status, output, None)
    } else if method == "GET" {
      if name == CURRENT_FILE
        && state.slow_current_reread
        && state.requests.iter().filter(|(m, p)| m == "GET" && p.ends_with(CURRENT_FILE)).count()
          == 2
      {
        thread::sleep(Duration::from_millis(5100));
      }
      if name == CURRENT_FILE && state.disconnect_current_get {
        return;
      }
      if let Some((resource, status)) = &state.get_status_override
        && resource == &name
      {
        (*status, b"private-response-user-secret".to_vec(), None)
      } else if state.existing_manifest && name.ends_with(".manifest.json") {
        (200, b"occupied".to_vec(), None)
      } else {
        match state.objects.get(&name) {
          Some(object) => {
            let tag = object_etag(object);
            let weak = state.weak_etag || (state.weak_after_put && just_written);
            let tag = if weak { format!("W/{tag}") } else { tag };
            let mut output = object.bytes.clone();
            if weak && state.change_weak_body {
              output.push(b' ');
            }
            (200, output, (!state.omit_etag).then_some(tag))
          }
          None => (404, Vec::new(), None),
        }
      }
    } else if method == "PUT" {
      if headers.contains_key("if-match") || headers.contains_key("if-none-match") {
        state.conditional_puts += 1;
      }
      let disconnect = if name == CURRENT_FILE { state.disconnect_pointer.take() } else { None };
      if matches!(disconnect, Some(Disconnect::BeforeWrite)) {
        return;
      }
      if name == CURRENT_FILE && state.race_pointer {
        state.race_pointer = false;
        state.next_revision += 1;
        let revision = state.next_revision;
        if let Some(object) = state.objects.get_mut(&name) {
          object.revision = revision;
        }
      }
      let is_snapshot = name.starts_with("teyvatguide-sync-")
        && !name.starts_with("teyvatguide-sync-probe-")
        && !name.ends_with(".manifest.json")
        && name != CURRENT_FILE;
      if is_snapshot && state.fail_snapshot_put {
        (507, Vec::new(), None)
      } else {
        let existing = state.objects.get(&name);
        let none_failed =
          headers.get("if-none-match").is_some_and(|value| value == "*" && existing.is_some());
        let match_failed = headers
          .get("if-match")
          .is_some_and(|value| existing.is_none_or(|object| value != &object_etag(object)));
        let override_status = state.put_status_override.and_then(|(target, status)| {
          let matches_target = if name == CURRENT_FILE {
            target == PutTarget::Current
          } else if name.starts_with("teyvatguide-sync-probe-") {
            match target {
              PutTarget::Current => false,
              PutTarget::DuplicateNoneMatch => none_failed,
              PutTarget::StaleIfMatch => match_failed,
              PutTarget::CorrectIfMatch => headers.contains_key("if-match") && !match_failed,
            }
          } else {
            false
          };
          matches_target.then_some(status)
        });
        if let Some(status) = override_status {
          state.put_status_override = None;
          // 模拟拒绝条件写入却仍然改写了探针正文的服务。
          if status == 412 && name == initial::PROBE_FILE {
            state.objects.get_mut(&name).unwrap().bytes = body;
          }
          (status, b"private-response-user-secret".to_vec(), None)
        } else if !state.ignore_conditions && (none_failed || match_failed) {
          (412, Vec::new(), None)
        } else {
          let created = existing.is_none();
          state.next_revision += 1;
          let revision = state.next_revision;
          if matches!(disconnect, Some(Disconnect::AfterTruncate))
            || (state.damage_manifest_write && name.ends_with(".manifest.json"))
            || (state.damage_snapshot_write && is_snapshot)
          {
            body.truncate(body.len() / 2);
          }
          state.objects.insert(name.clone(), Object { bytes: body, revision });
          if name == CURRENT_FILE && state.disconnect_readback {
            state.disconnect_current_get = true;
          }
          if disconnect.is_some() {
            return;
          }
          (if created { 201 } else { 204 }, Vec::new(), None)
        }
      }
    } else {
      (405, Vec::new(), None)
    }
  };
  let framing = if method == "GET" && name == CURRENT_FILE && status == 200 {
    state.lock().unwrap().current_framing
  } else {
    ResponseFraming::ContentLength
  };
  let mut response = format!("HTTP/1.1 {status} Test\r\nConnection: close\r\n");
  match framing {
    ResponseFraming::ContentLength => {
      response.push_str(&format!("Content-Length: {}\r\n", output.len()));
    }
    ResponseFraming::Chunked => response.push_str("Transfer-Encoding: chunked\r\n"),
    ResponseFraming::CloseDelimited => (),
  }
  if let Some(etag) = etag {
    response.push_str(&format!("ETag: {etag}\r\n"));
  }
  if status == 302 {
    response.push_str("Location: /should-not-follow\r\n");
  }
  response.push_str("\r\n");
  if stream.write_all(response.as_bytes()).is_err() {
    return;
  }
  if matches!(framing, ResponseFraming::Chunked) {
    for chunk in output.chunks(512) {
      if write!(stream, "{:x}\r\n", chunk.len()).is_err()
        || stream.write_all(chunk).is_err()
        || stream.write_all(b"\r\n").is_err()
      {
        return;
      }
    }
    let _ = stream.write_all(b"0\r\n\r\n");
  } else {
    let _ = stream.write_all(&output);
  }
}

/// 在 Tauri 运行时执行单个异步测试步骤。
///
/// @since Beta v0.14.2
fn run<T>(future: impl Future<Output = T>) -> T {
  tauri::async_runtime::block_on(future)
}

/// 给传输测试的合成文本加上固定 v3 版本，业务形状另由记录层测试。
/// @since Beta v0.14.2
fn transport_fixture(text: &str) -> String {
  serde_json::json!({"version": 3, "test": text}).to_string()
}

/// 使用合成账号上传指定版本的 JSON 到本机测试服务。
///
/// @since Beta v0.14.2
fn upload_outcome(server: &FakeServer, snapshot: &str) -> Result<PublishOutcome, String> {
  run(upload_snapshot(&server.url(), "user".into(), "secret".into(), false, true, async {
    Ok(snapshot.into())
  }))
}

/// 仅完整确认后才把 ID 交给要求发布成功的测试。
/// @since Beta v0.14.2
fn upload_json(server: &FakeServer, snapshot: &str) -> Result<String, String> {
  upload_outcome(server, snapshot).map(|outcome| {
    assert!(outcome.current_confirmed);
    outcome.snapshot_id
  })
}

/// 以原测试文本为输入发布可验证的 v3 快照。
/// @since Beta v0.14.2
fn upload(server: &FakeServer, text: &str) -> Result<String, String> {
  upload_json(server, &transport_fixture(text))
}

/// 用与 IPC 一致的序列化检查发布结果，不让测试依赖 Rust 内部成员。
/// @since Beta v0.14.2
fn serialized_publish(server: &FakeServer, text: &str) -> Result<serde_json::Value, String> {
  upload_outcome(server, &transport_fixture(text))
    .map(|outcome| serde_json::to_value(outcome).unwrap())
}

/// 未确认 current 时，IPC 仍返回独立可恢复的新 ID，并明确原因。
/// @since Beta v0.14.2
fn assert_recoverable_publish(
  server: &FakeServer,
  outcome: serde_json::Value,
  issue: &str,
  payload: &str,
) {
  let id = outcome["snapshotId"].as_str().unwrap();
  assert_eq!(
    outcome,
    serde_json::json!({
      "snapshotId": id,
      "sha256": digest(transport_fixture(payload).as_bytes()),
      "historicalVerified": true,
      "currentConfirmed": false,
      "currentIssue": issue
    })
  );
  assert_eq!(download_history(server, id).unwrap(), payload);
}

/// 测试连接失败分支；若意外轮询快照导出则立即失败。
///
/// @since Beta v0.14.2
async fn unexpected_snapshot_loader() -> Result<String, String> {
  panic!("连接预检失败时不应轮询导出")
}

/// 使用合成账号下载当前或指定历史快照的原始 JSON。
///
/// @since Beta v0.14.2
fn download_json(server: &FakeServer, id: Option<&str>) -> Result<String, String> {
  run(download_snapshot(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    id.map(str::to_owned),
  ))
}

/// 读回传输用例写入的合成文本。
/// @since Beta v0.14.2
fn fixture_text(snapshot: String) -> String {
  serde_json::from_str::<serde_json::Value>(&snapshot).unwrap()["test"].as_str().unwrap().to_owned()
}

/// 读取 current 指向的合成文本。
/// @since Beta v0.14.2
fn download(server: &FakeServer) -> Result<String, String> {
  download_json(server, None).map(fixture_text)
}

/// 直接恢复指定历史清单的合成文本。
/// @since Beta v0.14.2
fn download_history(server: &FakeServer, id: &str) -> Result<String, String> {
  download_json(server, Some(id)).map(fixture_text)
}

/// 地址认证边界和明文授权不允许被隐式绕过。
///
/// @since Beta v0.14.2
#[test]
fn directory_and_transport_validation() {
  assert!(parse_directory("https://example.test/dav", false).is_ok());
  assert_eq!(parse_directory("http://127.0.0.1:8080/dav/", false).unwrap_err(), INSECURE_HTTP);
  assert!(parse_directory("http://127.0.0.1:8080/dav/", true).is_ok());
  for value in [
    "https://user:pass@example.test/dav",
    "https://@example.test/dav",
    "https://example.test/dav?token=x",
    "https://example.test/dav#fragment",
    "file:///tmp/dav",
    "https://example.test/\npath",
  ] {
    assert_eq!(parse_directory(value, true).unwrap_err(), INVALID_URL);
  }
}

/// 强 ETag 必须是唯一的合法实体标签。
///
/// @since Beta v0.14.2
#[test]
fn only_single_strong_etag_is_accepted() {
  let mut headers = HeaderMap::new();
  headers.insert(ETAG, HeaderValue::from_static("\"valid\""));
  assert!(strong_etag(&headers).is_some());
  headers.insert(ETAG, HeaderValue::from_static("W/\"weak\""));
  assert!(strong_etag(&headers).is_none());
  headers.insert(ETAG, HeaderValue::from_static("\"one\", \"two\""));
  assert!(strong_etag(&headers).is_none());
  headers.insert(ETAG, HeaderValue::from_static("\"first\""));
  headers.append(ETAG, HeaderValue::from_static("\"second\""));
  assert!(strong_etag(&headers).is_none());
}

/// 完成两次发布后，current 返回新快照，旧 ID 仍可恢复原内容。
///
/// @since Beta v0.14.2
#[test]
fn upload_download_and_previous_snapshot_remains() {
  let server = FakeServer::new();
  let old = r#"{"from":"windows","value":1}"#;
  let new = r#"{"from":"windows","value":2}"#;
  assert_eq!(download(&server).unwrap_err(), NOT_FOUND);
  let old_id = upload(&server, old).unwrap();
  assert_eq!(download(&server).unwrap(), old);
  let new_id = upload(&server, new).unwrap();
  assert_ne!(new_id, old_id);
  assert_eq!(download(&server).unwrap(), new);
  assert_eq!(download_history(&server, &old_id).unwrap(), old);
  assert_eq!(download_history(&server, &new_id).unwrap(), new);
  let state = server.state.lock().unwrap();
  assert!(state.objects.contains_key(&format!("teyvatguide-sync-{old_id}.manifest.json")));
  assert!(state.saw_basic_auth);
}

/// 只有固定 v3 快照可发布；current 预检失败时不得触发导出或写入。
/// @since Beta v0.14.2
#[test]
fn legacy_snapshot_versions_are_rejected_before_any_put() {
  let server = FakeServer::new();
  let current_payload = r#"{"version":3,"tables":{}}"#;
  let current = upload_json(&server, current_payload).unwrap();
  let history = manifest_filename(Uuid::parse_str(&current).unwrap());
  let original_manifest = server.state.lock().unwrap().objects[&history].bytes.clone();
  for version in [1, 2] {
    let mut metadata: serde_json::Value = serde_json::from_slice(&original_manifest).unwrap();
    metadata["format_version"] = serde_json::json!(version);
    server.state.lock().unwrap().objects.get_mut(&history).unwrap().bytes =
      serde_json::to_vec(&metadata).unwrap();
    assert_eq!(download_json(&server, Some(&current)).unwrap_err(), VERSION_UNSUPPORTED);
    server.state.lock().unwrap().objects.get_mut(&history).unwrap().bytes =
      original_manifest.clone();
  }
  for version in [1, 2] {
    let body = format!(r#"{{"version":{version},"tables":{{}}}}"#);
    server.state.lock().unwrap().requests.clear();
    assert_eq!(upload_json(&server, &body).unwrap_err(), VERSION_UNSUPPORTED);
    assert_eq!(download_json(&server, Some(&current)).unwrap(), current_payload);
    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
  }
}

/// 新目录也必须在条件探针前拒绝旧版、未来版和畸形 payload，避免任何 PUT。
/// @since Beta v0.14.2
#[test]
fn invalid_payload_versions_are_rejected_before_probe_put() {
  for (body, expected) in [
    (r#"{"version":1,"tables":{}}"#, VERSION_UNSUPPORTED),
    (r#"{"version":2,"tables":{}}"#, VERSION_UNSUPPORTED),
    (r#"{"version":4,"tables":{}}"#, VERSION_UNSUPPORTED),
    (r#"{"version":0,"tables":{}}"#, INTEGRITY),
    (r#"{}"#, INTEGRITY),
    (r#"[3]"#, INTEGRITY),
  ] {
    let server = FakeServer::new();
    assert_eq!(upload_json(&server, body).unwrap_err(), expected, "{body}");
    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method != "PUT"));
    assert!(state.objects.is_empty());
  }
}

/// v3 发布使用配套的 current 和历史清单，且可按 ID 恢复历史 v3 内容。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_uses_paired_manifests_and_reads_history() {
  let server = FakeServer::new();
  let first_payload = r#"{"version":3,"tables":{"test":"earlier"}}"#;
  let second_payload = r#"{"version":3,"tables":{"test":"later"}}"#;
  let before = upload_json(&server, first_payload).unwrap();
  let after = upload_json(&server, second_payload).unwrap();
  assert_eq!(download_json(&server, None).unwrap(), second_payload);
  assert_eq!(download_json(&server, Some(&before)).unwrap(), first_payload);
  assert_eq!(download_json(&server, Some(&after)).unwrap(), second_payload);
  let state = server.state.lock().unwrap();
  let current =
    serde_json::from_slice::<serde_json::Value>(&state.objects[CURRENT_FILE].bytes).unwrap();
  assert_eq!(current["format_version"], MANIFEST_FORMAT_VERSION);
  let manifest = manifest_filename(Uuid::parse_str(&after).unwrap());
  assert_eq!(
    current,
    serde_json::from_slice::<serde_json::Value>(&state.objects[&manifest].bytes).unwrap()
  );
}

/// 已升级的目录拒绝再次发布 v1/v2 内容，不将 payload 改写成 v3。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_directory_rejects_legacy_payload_without_writes() {
  let server = FakeServer::new();
  upload_json(&server, r#"{"version":3,"tables":{"test":"earlier"}}"#).unwrap();
  let previous = server.state.lock().unwrap().objects[CURRENT_FILE].clone();
  for version in [1, 2] {
    let body = format!(r#"{{"version":{version},"tables":{{"test":"later"}}}}"#);
    server.state.lock().unwrap().requests.clear();
    assert_eq!(upload_json(&server, &body).unwrap_err(), VERSION_UNSUPPORTED);
    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
    assert_eq!(state.objects[CURRENT_FILE].bytes, previous.bytes);
    assert_eq!(state.objects[CURRENT_FILE].revision, previous.revision);
  }
}

/// v3 内容与清单不匹配时，读端和发布预检均不尝试写入。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_mismatched_versions_block_all_writes() {
  for wrong_version in [1, 2, 4] {
    let server = FakeServer::new();
    let body = r#"{"version":3,"tables":{}}"#;
    let id = upload_json(&server, &body).unwrap();
    let (previous, revision, count) = {
      let mut state = server.state.lock().unwrap();
      let mut pointer: serde_json::Value =
        serde_json::from_slice(&state.objects[CURRENT_FILE].bytes).unwrap();
      pointer["format_version"] = serde_json::json!(wrong_version);
      let previous = serde_json::to_vec(&pointer).unwrap();
      state.objects.get_mut(CURRENT_FILE).unwrap().bytes = previous.clone();
      state.requests.clear();
      (previous, state.next_revision, state.objects.len())
    };
    assert_eq!(download_json(&server, None).unwrap_err(), VERSION_UNSUPPORTED);
    assert_eq!(
      run(upload_snapshot(
        &server.url(),
        "user".into(),
        "secret".into(),
        false,
        true,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err(),
      VERSION_UNSUPPORTED
    );
    assert_eq!(download_json(&server, Some(&id)).unwrap(), body);
    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
    assert_eq!((state.next_revision, state.objects.len()), (revision, count));
    assert_eq!(state.objects[CURRENT_FILE].bytes, previous);
  }
}

/// v3 清单与非 v3 payload 的长度和摘要均匹配时，latest、history 和发布预检仍须拒绝。
/// @since Beta v0.14.2
#[test]
fn v3_manifest_rejects_non_v3_payload_with_matching_integrity() {
  for version in [1, 2, 4] {
    let server = FakeServer::new();
    let id = upload_json(&server, r#"{"version":3,"tables":{}}"#).unwrap();
    let payload = format!(r#"{{"version":{version},"tables":{{}}}}"#);
    let uuid = Uuid::parse_str(&id).unwrap();
    let snapshot_file = snapshot_filename(uuid);
    let manifest_file = manifest_filename(uuid);
    let mut metadata: SnapshotMetadata =
      serde_json::from_slice(&server.state.lock().unwrap().objects[CURRENT_FILE].bytes).unwrap();
    metadata.byte_length = payload.len() as u64;
    metadata.sha256 = digest(payload.as_bytes());
    let metadata_bytes = serde_json::to_vec(&metadata).unwrap();
    let (previous_current, previous_revision, object_count) = {
      let mut state = server.state.lock().unwrap();
      state.objects.get_mut(&snapshot_file).unwrap().bytes = payload.into_bytes();
      state.objects.get_mut(CURRENT_FILE).unwrap().bytes = metadata_bytes.clone();
      state.objects.get_mut(&manifest_file).unwrap().bytes = metadata_bytes;
      state.requests.clear();
      let current = state.objects[CURRENT_FILE].clone();
      (current.bytes, current.revision, state.objects.len())
    };

    assert_eq!(download_json(&server, None).unwrap_err(), VERSION_UNSUPPORTED);
    assert_eq!(download_json(&server, Some(&id)).unwrap_err(), VERSION_UNSUPPORTED);
    assert_eq!(
      run(upload_snapshot(
        &server.url(),
        "user".into(),
        "secret".into(),
        false,
        true,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err(),
      VERSION_UNSUPPORTED
    );

    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
    assert_eq!(state.objects.len(), object_count);
    assert_eq!(state.objects[CURRENT_FILE].bytes, previous_current);
    assert_eq!(state.objects[CURRENT_FILE].revision, previous_revision);
  }
}

/// 清单版本不受支持时，即使内容和摘要一致也不能拉取或覆盖。
///
/// @since Beta v0.14.2
#[test]
fn unsupported_manifest_version_rejects_without_writes() {
  let server = FakeServer::new();
  let body = r#"{"version":3,"tables":{}}"#;
  let id = upload_json(&server, body).unwrap();
  let previous = {
    let mut state = server.state.lock().unwrap();
    let pointer = state.objects.get_mut(CURRENT_FILE).unwrap();
    let mut metadata: serde_json::Value = serde_json::from_slice(&pointer.bytes).unwrap();
    metadata["format_version"] = serde_json::json!(2);
    pointer.bytes = serde_json::to_vec(&metadata).unwrap();
    let previous = pointer.clone();
    state.requests.clear();
    previous
  };
  assert_eq!(download_json(&server, None).unwrap_err(), VERSION_UNSUPPORTED);
  assert_eq!(
    run(upload_snapshot(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      unexpected_snapshot_loader(),
    ))
    .unwrap_err(),
    VERSION_UNSUPPORTED
  );
  assert_eq!(download_json(&server, Some(&id)).unwrap(), body);
  let state = server.state.lock().unwrap();
  assert!(state.requests.iter().all(|(method, _)| method == "GET"));
  assert_eq!(state.objects[CURRENT_FILE].bytes, previous.bytes);
  assert_eq!(state.objects[CURRENT_FILE].revision, previous.revision);
}

/// 服务端不遵循条件写入或只提供弱 ETag 时不得修改旧指针。
///
/// @since Beta v0.14.2
#[test]
fn unsafe_servers_are_rejected_without_replacing_previous_pointer() {
  for weak in [false, true] {
    let server = FakeServer::new();
    upload(&server, "old").unwrap();
    let old_pointer = server.state.lock().unwrap().objects.get(CURRENT_FILE).unwrap().bytes.clone();
    {
      let mut state = server.state.lock().unwrap();
      state.weak_etag = weak;
      state.ignore_conditions = !weak;
    }
    assert_eq!(upload(&server, "new").unwrap_err(), UNSUPPORTED);
    assert_eq!(server.state.lock().unwrap().objects.get(CURRENT_FILE).unwrap().bytes, old_pointer);
  }
}

/// 创建快照失败或并发指针更新不得覆盖旧快照。
///
/// @since Beta v0.14.2
#[test]
fn failed_upload_and_conflict_preserve_previous_snapshot() {
  let server = FakeServer::new();
  let old_id = upload(&server, "old").unwrap();
  server.state.lock().unwrap().fail_snapshot_put = true;
  assert_eq!(upload(&server, "new").unwrap_err(), HTTP_ERROR);
  assert_eq!(download(&server).unwrap(), "old");
  {
    let mut state = server.state.lock().unwrap();
    state.fail_snapshot_put = false;
    state.race_pointer = true;
  }
  assert_recoverable_publish(
    &server,
    serialized_publish(&server, "new").unwrap(),
    "conflict",
    "new",
  );
  assert_eq!(download(&server).unwrap(), "old");
  assert_eq!(download_history(&server, &old_id).unwrap(), "old");
}

/// 验证指定 PUT 失败的对外分类，以及旧指针和历史恢复均不受影响。
///
/// @since Beta v0.14.2
fn assert_put_failure_preserves_previous(target: PutTarget, status: u16, error: &str) {
  let server = FakeServer::new();
  let old_id = upload(&server, "old").unwrap();
  let old_pointer = {
    let mut state = server.state.lock().unwrap();
    state.put_status_override = Some((target, status));
    state.objects[CURRENT_FILE].clone()
  };
  if target == PutTarget::Current {
    assert_recoverable_publish(&server, serialized_publish(&server, "new").unwrap(), error, "new");
  } else {
    assert_eq!(upload(&server, "new").unwrap_err(), error, "{target:?}, HTTP {status}");
  }
  assert_eq!(download_history(&server, &old_id).unwrap(), "old");
  let state = server.state.lock().unwrap();
  assert!(state.put_status_override.is_none(), "{target:?} did not return HTTP {status}");
  assert_eq!(state.objects[CURRENT_FILE].bytes, old_pointer.bytes);
  assert_eq!(state.objects[CURRENT_FILE].revision, old_pointer.revision);
}

/// 最终 current PUT 仅将 412 和认证拒绝判为明确拒绝，其余失败仍须核对。
///
/// @since Beta v0.14.2
#[test]
fn final_current_put_distinguishes_rejection_from_unknown() {
  for (status, issue) in [
    (401, "auth"),
    (403, "auth"),
    (412, "conflict"),
    (409, "unknown"),
    (500, "unknown"),
    (503, "unknown"),
  ] {
    assert_put_failure_preserves_previous(PutTarget::Current, status, issue);
  }
}

/// 三次后续条件探针的认证拒绝都不是条件写入能力不受支持。
///
/// @since Beta v0.14.2
#[test]
fn later_probe_puts_report_auth_rejection() {
  for target in [PutTarget::DuplicateNoneMatch, PutTarget::StaleIfMatch, PutTarget::CorrectIfMatch]
  {
    for status in [401, 403] {
      assert_put_failure_preserves_previous(target, status, AUTH);
    }
  }
}

/// 临时 HTTP 错误没有提供条件写入不受支持的证据。
///
/// @since Beta v0.14.2
#[test]
fn later_probe_puts_report_service_unavailable_as_http_error() {
  for target in [PutTarget::DuplicateNoneMatch, PutTarget::StaleIfMatch, PutTarget::CorrectIfMatch]
  {
    assert_put_failure_preserves_previous(target, 503, HTTP_ERROR);
  }
}

/// 正常发布返回同一个可恢复的 ID，并标记已确认 current。
/// @since Beta v0.14.2
#[test]
fn publish_ipc_preserves_id_on_success() {
  let server = FakeServer::new();
  let result = serialized_publish(&server, "new").unwrap();
  let id = result["snapshotId"].as_str().expect("IPC must contain a snapshot ID");
  assert!(parse_snapshot_id(id).is_some());
  assert_eq!(
    result,
    serde_json::json!({
      "snapshotId": id,
      "sha256": digest(transport_fixture("new").as_bytes()),
      "historicalVerified": true,
      "currentConfirmed": true,
      "currentIssue": null
    })
  );
  assert_eq!(download_history(&server, id).unwrap(), "new");
}

/// current 成功写入但读回失败时，历史 ID 仍须返回，且不重试 PUT。
/// @since Beta v0.14.2
#[test]
fn failed_current_readback_preserves_verified_history_id() {
  let server = FakeServer::new();
  server.state.lock().unwrap().disconnect_readback = true;
  let result = serialized_publish(&server, "new").unwrap();
  assert_recoverable_publish(&server, result, "unknown", "new");
  let state = server.state.lock().unwrap();
  let writes: Vec<_> =
    state.requests.iter().filter(|(method, _)| method != "GET" && method != "PROPFIND").collect();
  assert_eq!(writes.len(), 7); // 四次探针、两次历史对象、一次 current。
  assert_eq!(writes.iter().filter(|(_, path)| path.ends_with(CURRENT_FILE)).count(), 1);
}

/// 确认独立清单的写入结果之前，不得变更 current。
///
/// @since Beta v0.14.2
#[test]
fn damaged_manifest_prevents_publish() {
  let server = FakeServer::new();
  let old_id = upload(&server, "old").unwrap();
  server.state.lock().unwrap().damage_manifest_write = true;
  assert_eq!(upload(&server, "new").unwrap_err(), INTEGRITY);
  assert_eq!(download(&server).unwrap(), "old");
  assert_eq!(download_history(&server, &old_id).unwrap(), "old");
}

/// 指针提交前后断线都报告未知状态，既不回滚也不删除历史快照。
///
/// @since Beta v0.14.2
#[test]
fn disconnect_before_or_after_publish_reports_unknown() {
  let server = FakeServer::new();
  let old_id = upload(&server, "old").unwrap();
  server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::BeforeWrite);
  let uncommitted = serialized_publish(&server, "uncommitted").unwrap();
  assert_recoverable_publish(&server, uncommitted, "unknown", "uncommitted");
  assert_eq!(download(&server).unwrap(), "old");
  server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::AfterCommit);
  let committed = serialized_publish(&server, "committed").unwrap();
  assert_recoverable_publish(&server, committed, "unknown", "committed");
  assert_eq!(download(&server).unwrap(), "committed");
  assert_eq!(download_history(&server, &old_id).unwrap(), "old");
  let state = server.state.lock().unwrap();
  assert_eq!(
    state
      .requests
      .iter()
      .filter(|(method, path)| method == "PUT" && path.ends_with(CURRENT_FILE))
      .count(),
    3
  );
}

/// 断线留下半个 current 时，新旧两个 ID 仍能恢复且不尝试修复指针。
///
/// @since Beta v0.14.2
#[test]
fn truncated_current_after_disconnect_is_recoverable_by_old_id() {
  let server = FakeServer::new();
  let old_id = upload(&server, "old").unwrap();
  server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::AfterTruncate);
  let interrupted = serialized_publish(&server, "interrupted").unwrap();
  assert_recoverable_publish(&server, interrupted, "unknown", "interrupted");
  let error = download(&server).unwrap_err();
  assert_eq!(error, INVALID_METADATA);
  assert!(error.contains("之前的快照 ID"));
  assert_eq!(upload(&server, "replacement").unwrap_err(), INVALID_METADATA);
  let (truncated, request_count) = {
    let state = server.state.lock().unwrap();
    (state.objects[CURRENT_FILE].bytes.clone(), state.request_count)
  };
  assert_eq!(download_history(&server, &old_id).unwrap(), "old");
  let state = server.state.lock().unwrap();
  assert_eq!(state.request_count, request_count + 2);
  assert_eq!(state.objects[CURRENT_FILE].bytes, truncated);
}

/// 快照被破坏或信封试图引用其他路径时绝不返回数据。
///
/// @since Beta v0.14.2
#[test]
fn corrupted_snapshot_and_untrusted_metadata_are_rejected() {
  let server = FakeServer::new();
  let id = upload(&server, "original").unwrap();
  let name = format!("teyvatguide-sync-{id}.json");
  server.state.lock().unwrap().objects.get_mut(&name).unwrap().bytes =
    transport_fixture("tampered").into_bytes();
  // 数据同长度但哈希不匹配；current 与历史下载都必须拒绝。
  assert_eq!(download(&server).unwrap_err(), INTEGRITY);
  assert_eq!(download_history(&server, &id).unwrap_err(), INTEGRITY);
  assert_eq!(upload(&server, "replacement").unwrap_err(), INTEGRITY);
  {
    let mut state = server.state.lock().unwrap();
    let pointer = &mut state.objects.get_mut(CURRENT_FILE).unwrap().bytes;
    let mut value: serde_json::Value = serde_json::from_slice(pointer).unwrap();
    value["snapshot_file"] = serde_json::Value::String("../other.json".into());
    *pointer = serde_json::to_vec(&value).unwrap();
  }
  assert_eq!(download(&server).unwrap_err(), INVALID_METADATA);
}

/// 版本只接受对象中唯一的正整数；未知版本不能掩盖损坏的 JSON。
///
/// @since Beta v0.14.2
#[test]
fn malformed_manifest_versions_are_invalid_metadata() {
  for body in [
    "{}",
    "[2]",
    r#"{"format_version":0}"#,
    r#"{"format_version":-2}"#,
    r#"{"format_version":2.0}"#,
    r#"{"format_version":2e0}"#,
    r#"{"format_version":"2"}"#,
    r#"{"format_version":true}"#,
    r#"{"format_version":null}"#,
    r#"{"format_version":1,"format_version":2}"#,
    r#"{"format_version":2,"format\u005fversion":2}"#,
    r#"{"format_version":2,"future":[}"#,
    r#"{"format_version":2} {}"#,
  ] {
    assert_eq!(parse_metadata(body.as_bytes(), None).err(), Some(INVALID_METADATA), "{body}");
  }
  let invalid_utf8 = b"{\"format_version\":2,\"future\":\"\xff\"}";
  assert_eq!(parse_metadata(invalid_utf8, None).err(), Some(INVALID_METADATA));
  for body in [
    br#"{"format_version":1,"future":true}"# as &[u8],
    br#"{"format_version":2,"future":true}"#,
    br#"{"format_version":4,"future":true}"#,
    br#"{"format_version":4294967296,"future":{"value":true}}"#,
  ] {
    assert_eq!(parse_metadata(body, None).err(), Some(VERSION_UNSUPPORTED));
  }
}

/// v3 历史清单的字节保持不变；未知 current 不触发导出或写入，且 v3 历史仍可读取。
///
/// @since Beta v0.14.2
#[test]
fn future_current_blocks_publish_without_touching_v3_history() {
  let server = FakeServer::new();
  let old_snapshot = "old";
  let old_id = upload(&server, old_snapshot).unwrap();
  assert_eq!(download(&server).unwrap(), old_snapshot);
  let manifest = format!("teyvatguide-sync-{old_id}.manifest.json");
  let snapshot = format!("teyvatguide-sync-{old_id}.json");
  let old_payload = transport_fixture(old_snapshot);
  let legacy_pointer = format!(
    r#"{{"format_version":3,"snapshot_id":"{old_id}","snapshot_file":"{snapshot}","byte_length":{},"sha256":"{}"}}"#,
    old_payload.len(),
    digest(old_payload.as_bytes())
  );
  let future_pointer = br#"{"format_version":4,"future":{"private-response":"do-not-follow"}}"#;
  let (revision, object_count) = {
    let mut state = server.state.lock().unwrap();
    assert_eq!(state.objects[CURRENT_FILE].bytes, legacy_pointer.as_bytes());
    assert_eq!(state.objects[&manifest].bytes, legacy_pointer.as_bytes());
    state.objects.get_mut(CURRENT_FILE).unwrap().bytes = future_pointer.to_vec();
    state.requests.clear();
    (state.next_revision, state.objects.len())
  };

  let error = run(upload_snapshot(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    unexpected_snapshot_loader(),
  ))
  .unwrap_err();
  assert_eq!(error, VERSION_UNSUPPORTED);
  assert_eq!(download(&server).unwrap_err(), VERSION_UNSUPPORTED);
  assert_eq!(download_history(&server, &old_id).unwrap(), old_snapshot);

  let state = server.state.lock().unwrap();
  assert_eq!(
    state.requests,
    [
      ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
      ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
      ("GET".to_string(), format!("/dav/{manifest}")),
      ("GET".to_string(), format!("/dav/{snapshot}")),
    ]
  );
  assert_eq!((state.next_revision, state.objects.len()), (revision, object_count));
  assert_eq!(state.objects[CURRENT_FILE].bytes, future_pointer.as_slice());
  assert_eq!(state.objects[&manifest].bytes, legacy_pointer.as_bytes());
}

/// 历史清单 404 时只可改读同 ID 的 current，仍需校验数据且全程只读。
/// @since Beta v0.14.2
#[test]
fn missing_history_only_falls_back_to_a_verified_matching_current() {
  let server = FakeServer::new();
  let id = upload(&server, "old").unwrap();
  let other_id = Uuid::new_v4().to_string();
  let manifest = format!("teyvatguide-sync-{id}.manifest.json");
  let snapshot = format!("teyvatguide-sync-{id}.json");
  let before_revision = {
    let mut state = server.state.lock().unwrap();
    state.objects.remove(&manifest).unwrap();
    state.requests.clear();
    state.next_revision
  };
  assert_eq!(download_history(&server, &id).unwrap(), "old");
  assert_eq!(download_history(&server, &other_id).unwrap_err(), HISTORY_NOT_FOUND);
  {
    let mut state = server.state.lock().unwrap();
    state.objects.get_mut(&snapshot).unwrap().bytes = transport_fixture("bad").into_bytes();
  }
  assert_eq!(download_history(&server, &id).unwrap_err(), INTEGRITY);
  server.state.lock().unwrap().objects.remove(CURRENT_FILE).unwrap();
  assert_eq!(download_history(&server, &id).unwrap_err(), HISTORY_NOT_FOUND);
  let state = server.state.lock().unwrap();
  let get_paths: Vec<_> = state
    .requests
    .iter()
    .map(|(method, path)| {
      assert_eq!(method, "GET");
      path.strip_prefix("/dav/").unwrap()
    })
    .collect();
  assert_eq!(
    get_paths,
    [
      &manifest,
      CURRENT_FILE,
      &snapshot,
      &format!("teyvatguide-sync-{other_id}.manifest.json"),
      CURRENT_FILE,
      &manifest,
      CURRENT_FILE,
      &snapshot,
      &manifest,
      CURRENT_FILE,
    ]
  );
  assert_eq!(state.next_revision, before_revision);
}

/// 非 404 的历史 GET 错误不触发 fallback，也不会误报协议不兼容。
/// @since Beta v0.14.2
#[test]
fn history_http_errors_do_not_fall_back_or_write() {
  let server = FakeServer::new();
  let id = upload(&server, "current").unwrap();
  let manifest = format!("teyvatguide-sync-{id}.manifest.json");
  for status in [410, 503] {
    {
      let mut state = server.state.lock().unwrap();
      state.get_status_override = Some((manifest.clone(), status));
      state.requests.clear();
    }
    assert_eq!(download_history(&server, &id).unwrap_err(), HTTP_ERROR);
    let state = server.state.lock().unwrap();
    assert_eq!(state.requests, [("GET".into(), format!("/dav/{manifest}"))]);
  }
  let error = run(upload_snapshot(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    unexpected_snapshot_loader(),
  ))
  .unwrap_err();
  assert_eq!(error, HTTP_ERROR);
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method == "GET"));
}

/// 从回环服务获取正式向导使用的发布前提。
/// @since Beta v0.14.2
fn scan(server: &FakeServer) -> DirectoryScan {
  run(scan_directory(&server.url(), "user".into(), "secret".into(), false, true, false)).unwrap()
}

/// 用包含有效四表结构的快照调用生产发布入口，覆盖扫描绑定和去重。
/// @since Beta v0.14.2
fn publish_record(
  server: &FakeServer,
  expectation: PublishExpectation,
  id: &str,
) -> Result<PublishOutcome, String> {
  use crate::sync::data::{PreparedSnapshot, validate_snapshot_fingerprint};
  let compare_existing = matches!(expectation, PublishExpectation::Existing { .. });
  run(upload_snapshot_checked_prepared(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    expectation,
    async {
      let snapshot = serde_json::json!({"version":3,"tables":{
        "SpiralAbyss":[],"RoleCombat":[],"HardChallenge":[],"GachaRecords":[{
          "id":id,"uid":"123456789","gachaType":"301","uigfType":"301",
          "time":"2026-01-01 12:00:00","itemId":"10001","name":"测试",
          "type":"角色","rank":"5","count":"1","updated":"2026-01-01 12:00:00"
        }]
      }})
      .to_string();
      let fingerprint =
        compare_existing.then(|| validate_snapshot_fingerprint(&snapshot)).transpose()?;
      Ok(PreparedSnapshot { snapshot, fingerprint })
    },
  ))
}

/// 用当前回环服务中的对象模拟下一次完整目录扫描。
/// @since Beta v0.14.2
fn refresh_listing(server: &FakeServer) {
  let mut state = server.state.lock().unwrap();
  let files = state.objects.keys().map(|name| format!(
    "<d:response><d:href>/dav/{name}</d:href><d:propstat><d:prop><d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"
  )).collect::<String>();
  let xml = String::from_utf8(valid_directory_listing()).unwrap();
  state.directory_body =
    Some(xml.replace("</d:multistatus>", &format!("{files}</d:multistatus>")).into_bytes());
  state.requests.clear();
}

/// 首次写入容量不足后只保留一个可复用探针，重试前检查未知对象和探针内容。
/// @since Beta v0.14.2
#[test]
fn retry_after_probe_validates_contents_and_bounds_remote_objects() {
  let server = FakeServer::new();
  refresh_listing(&server);
  server.state.lock().unwrap().fail_snapshot_put = true;
  assert_eq!(publish_record(&server, PublishExpectation::Empty, "1").unwrap_err(), HTTP_ERROR);
  refresh_listing(&server);
  let retry = scan(&server);
  assert!(matches!(retry.kind, DirectoryScanKind::Retry));
  let expected = retry.publish_expectation.unwrap();
  let probe = {
    let mut state = server.state.lock().unwrap();
    state.fail_snapshot_put = false;
    let probe = state.objects[initial::PROBE_FILE].clone();
    state.objects.insert("foreign.json".into(), probe.clone());
    probe
  };
  refresh_listing(&server);
  assert!(scan(&server).publish_expectation.is_none());
  assert_eq!(publish_record(&server, expected.clone(), "1").unwrap_err(), DIRECTORY_CHANGED);
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
  {
    let mut state = server.state.lock().unwrap();
    state.objects.remove("foreign.json");
    state.objects.get_mut(initial::PROBE_FILE).unwrap().bytes = b"other".to_vec();
  }
  refresh_listing(&server);
  assert!(scan(&server).publish_expectation.is_none());
  server.state.lock().unwrap().objects.insert(initial::PROBE_FILE.into(), probe);
  assert!(publish_record(&server, expected, "1").unwrap().current_confirmed);
  assert!(
    publish_record(&server, scan(&server).publish_expectation.unwrap(), "2")
      .unwrap()
      .current_confirmed
  );
  let state = server.state.lock().unwrap();
  assert_eq!(
    state.objects.keys().filter(|name| name.starts_with("teyvatguide-sync-probe-")).count(),
    1
  );
}

/// 中断恢复不能覆盖既有快照和清单，也不能用变化后的本机数据推进 current。
/// @since Beta v0.14.2
#[test]
fn resume_requires_identical_content_and_only_creates_missing_objects() {
  for has_manifest in [true, false] {
    let server = FakeServer::new();
    refresh_listing(&server);
    server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::BeforeWrite);
    let first = publish_record(&server, PublishExpectation::Empty, "1").unwrap();
    assert!(!first.current_confirmed);
    let id = first.snapshot_id;
    let manifest = format!("teyvatguide-sync-{id}.manifest.json");
    if !has_manifest {
      server.state.lock().unwrap().objects.remove(&manifest);
    }
    refresh_listing(&server);
    let expected = scan(&server).publish_expectation.unwrap();
    assert!(matches!(expected, PublishExpectation::Resume { .. }));
    assert!(
      publish_record(&server, expected.clone(), "2")
        .unwrap_err()
        .starts_with("WEBDAV_RESUME_MISMATCH")
    );
    assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
    let retry = publish_record(&server, expected, "1").unwrap();
    assert_eq!(retry.snapshot_id, id);
    assert!(retry.current_confirmed);
    let state = server.state.lock().unwrap();
    let wrote = |name: &str| state.requests.contains(&("PUT".into(), format!("/dav/{name}")));
    assert!(!wrote(&format!("teyvatguide-sync-{id}.json")));
    assert_eq!(wrote(&manifest), !has_manifest);
  }
}

/// 列表仅获取小清单，用户主动查看统计才读取数据并验证完整性。
/// @since Beta v0.14.2
#[test]
fn history_overview_never_downloads_payload_and_counts_verify_it() {
  let server = FakeServer::new();
  refresh_listing(&server);
  let published = publish_record(&server, PublishExpectation::Empty, "1").unwrap();
  let id = published.snapshot_id;
  let query = |counts| {
    run(snapshot_summaries(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      vec![id.clone()],
      counts,
      false,
    ))
    .unwrap()
    .remove(0)
  };
  refresh_listing(&server);
  let summary = query(false);
  assert!(summary.counts.is_none() && summary.byte_length.is_some() && summary.error.is_none());
  assert_eq!(
    server.state.lock().unwrap().requests,
    vec![("GET".into(), format!("/dav/teyvatguide-sync-{id}.manifest.json"))]
  );
  assert_eq!(query(true).counts.unwrap().gacha_records, 1);
  server
    .state
    .lock()
    .unwrap()
    .objects
    .get_mut(&format!("teyvatguide-sync-{id}.json"))
    .unwrap()
    .bytes
    .clear();
  assert_eq!(query(true).error.as_deref(), Some(INTEGRITY));
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method == "GET"));
}

/// 历史分页必须在切页前按服务器时间排序，未知时间排在最后，当前快照置顶。
/// @since Beta v0.14.2
#[test]
fn history_order_pins_current_and_uses_manifest_times() {
  let server = FakeServer::new();
  refresh_listing(&server);
  let current = publish_record(&server, PublishExpectation::Empty, "1").unwrap().snapshot_id;
  let mut xml = String::from_utf8(valid_directory_listing()).unwrap();
  let ids = [
    "00000000-0000-4000-8000-000000000001",
    "00000000-0000-4000-8000-000000000002",
    "00000000-0000-4000-8000-000000000003",
  ];
  for (id, date) in [
    (current.as_str(), ""),
    (ids[0], "unknown"),
    (ids[1], "Mon, 01 Jan 2024 00:00:00 GMT"),
    (ids[2], "Wed, 01 Jan 2025 00:00:00 GMT"),
  ] {
    xml = xml.replace("</d:multistatus>", &format!("<d:response><d:href>/dav/teyvatguide-sync-{id}.manifest.json</d:href><d:propstat><d:prop><d:resourcetype/><d:getlastmodified>{date}</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"));
  }
  server.state.lock().unwrap().directory_body = Some(xml.into_bytes());
  let result = scan(&server);
  assert!(result.history_listed);
  assert_eq!(result.history_ids, [current.as_str(), ids[2], ids[1], ids[0]]);
  server.state.lock().unwrap().directory_body = Some(b"invalid".to_vec());
  let unavailable = scan(&server);
  assert!(!unavailable.history_listed && unavailable.can_pull);
}

/// 可选时间的错误详情不妨碍连接；缺失、失败或重复的目录类型仍须拒绝。
/// @since Beta v0.14.2
#[test]
fn directory_optional_property_error_preserves_required_type_checks() {
  let base = url::Url::parse("https://example.invalid/dav/").unwrap();
  let root = String::from_utf8(valid_directory_listing()).unwrap();
  let parse = |body: &str| listing::parse_directory_listing(&base, body.as_bytes());
  let error = "<d:error><d:need-privileges><d:resource/></d:need-privileges></d:error>";
  let denied = format!(
    "<d:propstat><d:prop><d:getlastmodified/></d:prop>
      <d:status>HTTP/1.1 403 Forbidden</d:status>{error}
      <d:responsedescription>Unavailable</d:responsedescription></d:propstat>"
  );
  let xml = root.replace("</d:response>", &format!("{denied}</d:response>"));
  assert!(parse(&xml).unwrap().entries.is_empty());
  assert!(parse(&xml.replace("200 OK", "403 Forbidden")).is_err());
  assert!(parse(&xml.replace(error, &error.repeat(2))).is_err());
  let duplicate = xml
    .replace("<d:getlastmodified/>", "<d:resourcetype/>")
    .replace("403 Forbidden", "200 OK")
    .replace(error, "");
  assert!(parse(&duplicate).is_err());
}

/// 两个成功属性组按任意顺序返回时按时间降序排列，失败组的时间按未知处理。
/// @since Beta v0.14.2
#[test]
fn history_order_uses_separate_successful_propstats() {
  let base = url::Url::parse("https://example.invalid/dav/").unwrap();
  let mut xml = String::from_utf8(valid_directory_listing()).unwrap();
  let unknown = "00000000-0000-4000-8000-000000000001";
  let old = "00000000-0000-4000-8000-000000000002";
  let new = "00000000-0000-4000-8000-000000000003";
  let file = "<d:propstat><d:prop><d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>";
  for (id, date, status, time_first) in [
    (old, "Mon, 01 Jan 2024 00:00:00 GMT", "200 OK", false),
    (new, "Wed, 01 Jan 2025 00:00:00 GMT", "200 OK", true),
    (unknown, "Tue, 01 Jan 2030 00:00:00 GMT", "403 Forbidden", false),
  ] {
    let modified = format!(
      "<d:propstat><d:prop><d:getlastmodified>{date}</d:getlastmodified></d:prop>
        <d:status>HTTP/1.1 {status}</d:status></d:propstat>"
    );
    let props = if time_first { format!("{modified}{file}") } else { format!("{file}{modified}") };
    let entry = format!(
      "<d:response><d:href>/dav/teyvatguide-sync-{id}.manifest.json</d:href>{props}</d:response>"
    );
    xml = xml.replace("</d:multistatus>", &format!("{entry}</d:multistatus>"));
  }
  let listing = listing::parse_directory_listing(&base, xml.as_bytes()).unwrap();
  assert_eq!(listing::recognized_history_ids(&listing.entries, None), [new, old, unknown]);
}

/// 扫描独立返回已验证的当前摘要和历史清单状态，不能把可拉取误判为可确认发布。
/// @since Beta v0.14.2
#[test]
fn scan_reports_verified_digest_independently_of_publish_support() {
  let server = FakeServer::new();
  refresh_listing(&server);
  let empty = scan(&server);
  assert!(empty.snapshot_sha256.is_none() && !empty.history_verified);
  let published = publish_record(&server, empty.publish_expectation.unwrap(), "1").unwrap();
  let id = &published.snapshot_id;
  server.state.lock().unwrap().weak_etag = true;
  let weak = scan(&server);
  assert!(weak.can_pull && weak.publish_expectation.is_none());
  let wire = serde_json::to_value(weak).unwrap();
  assert_eq!(wire["snapshotSha256"], published.sha256);
  assert_eq!(wire["historyVerified"], true);

  {
    let mut state = server.state.lock().unwrap();
    state.weak_etag = false;
    state.objects.remove(&format!("teyvatguide-sync-{id}.manifest.json")).unwrap();
  }
  let missing = scan(&server);
  assert!(missing.can_pull && missing.publish_expectation.is_none() && !missing.history_verified);
  assert_eq!(missing.snapshot_sha256, Some(published.sha256));

  server.state.lock().unwrap().objects.remove(&format!("teyvatguide-sync-{id}.json")).unwrap();
  let invalid = scan(&server);
  assert_eq!(invalid.snapshot_id.as_ref(), Some(id));
  assert!(!invalid.can_pull && invalid.snapshot_sha256.is_none() && !invalid.history_verified);
}

/// 扫描后新增、替换、删除或同 ID 不同摘要均在任何写入前拒绝。
/// @since Beta v0.14.2
#[test]
fn publish_requires_the_scanned_snapshot_and_deduplicates_unchanged_records() {
  let server = FakeServer::new();
  server.state.lock().unwrap().directory_body = Some(valid_directory_listing());
  let empty = scan(&server).publish_expectation.unwrap();
  let a = publish_record(&server, empty.clone(), "1").unwrap();
  let original = scan(&server).publish_expectation.unwrap();
  let wire = serde_json::to_value(&original).unwrap();
  assert_eq!(
    wire,
    serde_json::json!({"kind":"existing","snapshotId":a.snapshot_id,"sha256":a.sha256})
  );
  let reject = |expected| {
    server.state.lock().unwrap().requests.clear();
    assert_eq!(publish_record(&server, expected, "3").unwrap_err(), DIRECTORY_CHANGED);
    assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
  };
  reject(empty);
  reject(PublishExpectation::Existing {
    snapshot_id: a.snapshot_id.clone(),
    sha256: "0".repeat(64),
  });
  let same = publish_record(&server, original.clone(), "1").unwrap();
  assert_eq!(same.unchanged, Some(true));
  assert_eq!(same.snapshot_id, a.snapshot_id);
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
  let b = publish_record(&server, original.clone(), "2").unwrap();
  assert!(b.current_confirmed);
  reject(original.clone());
  assert_eq!(scan(&server).snapshot_id, Some(b.snapshot_id));
  server.state.lock().unwrap().objects.remove(CURRENT_FILE);
  reject(original);
}

/// 核对只读取，比较正好匹配的 current、独立清单和快照内容，不返回任何记录。
/// @since Beta v0.14.2
#[test]
fn check_publish_only_confirms_fully_verified_matching_current() {
  let server = FakeServer::new();
  server.state.lock().unwrap().directory_body = Some(valid_directory_listing());
  let before = publish_record(&server, PublishExpectation::Empty, "1").unwrap().snapshot_id;
  server.state.lock().unwrap().disconnect_pointer = Some(Disconnect::AfterCommit);
  let published = serde_json::to_value(
    publish_record(&server, scan(&server).publish_expectation.unwrap(), "2").unwrap(),
  )
  .unwrap();
  let id = published["snapshotId"].as_str().unwrap();
  assert_eq!(published["currentIssue"], "unknown");
  let revision = {
    let mut state = server.state.lock().unwrap();
    state.requests.clear();
    state.next_revision
  };
  let check = |id: &str, unsafe_http| {
    run(check_publish(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      unsafe_http,
      id.to_owned(),
      published["sha256"].as_str().unwrap().to_owned(),
    ))
    .map(|status| serde_json::to_value(status).unwrap())
  };
  assert_eq!(check(id, false).unwrap_err(), INSECURE_HTTP);
  assert_eq!(check("bad-id", true).unwrap_err(), INVALID_SNAPSHOT_ID);
  assert!(server.state.lock().unwrap().requests.is_empty());
  assert_eq!(check(&before, true).unwrap(), serde_json::json!({"currentConfirmed": false}));
  assert_eq!(check(id, true).unwrap(), serde_json::json!({"currentConfirmed": true}));

  assert_eq!(
    run(check_publish(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      id.to_owned(),
      "0".repeat(64)
    ))
    .unwrap_err(),
    INTEGRITY
  );
  let (payload, manifest) = {
    let mut state = server.state.lock().unwrap();
    let payload = state.objects.get_mut(&format!("teyvatguide-sync-{id}.json")).unwrap();
    let saved = std::mem::replace(&mut payload.bytes, transport_fixture("bad").into_bytes());
    (saved, format!("teyvatguide-sync-{id}.manifest.json"))
  };
  assert_eq!(check(id, true).unwrap_err(), INTEGRITY);
  {
    let mut state = server.state.lock().unwrap();
    state.objects.get_mut(&format!("teyvatguide-sync-{id}.json")).unwrap().bytes = payload;
    state.objects.remove(&manifest).unwrap();
  }
  assert_eq!(check(id, true).unwrap_err(), HISTORY_UNSAFE);
  let mut state = server.state.lock().unwrap();
  state.objects.remove(CURRENT_FILE).unwrap();
  drop(state);
  assert_eq!(check(id, true).unwrap(), serde_json::json!({"currentConfirmed": false}));
  let state = server.state.lock().unwrap();
  assert_eq!(state.next_revision, revision);
  assert!(state.requests.iter().all(|(method, _)| method == "GET"));
}

/// 历史 ID 须为规范 UUID，清单须绑定请求 ID，并通过版本、长度与摘要格式校验。
///
/// @since Beta v0.14.2
#[test]
fn invalid_history_ids_and_manifests_are_rejected() {
  let server = FakeServer::new();
  for invalid in ["../current.json", "%2f", "00000000-0000-4000-0000-000000000000"] {
    assert_eq!(download_history(&server, invalid).unwrap_err(), INVALID_SNAPSHOT_ID);
  }
  assert_eq!(server.state.lock().unwrap().request_count, 0);
  let absent = Uuid::new_v4().to_string();
  assert_eq!(download_history(&server, &absent).unwrap_err(), HISTORY_NOT_FOUND);
  let id = upload(&server, "original").unwrap();
  let name = format!("teyvatguide-sync-{id}.manifest.json");
  let original: serde_json::Value =
    serde_json::from_slice(&server.state.lock().unwrap().objects[&name].bytes).unwrap();
  for (field, replacement, error) in [
    ("format_version", serde_json::json!(1), VERSION_UNSUPPORTED),
    ("format_version", serde_json::json!(2), VERSION_UNSUPPORTED),
    ("format_version", serde_json::json!(4), VERSION_UNSUPPORTED),
    ("future_field", serde_json::json!(true), INVALID_METADATA),
    ("byte_length", serde_json::json!(MAX_SNAPSHOT_BYTES + 1), INVALID_METADATA),
    ("sha256", serde_json::json!("g".repeat(64)), INVALID_METADATA),
    ("snapshot_file", serde_json::json!("../other.json"), INVALID_METADATA),
  ] {
    let mut metadata = original.clone();
    metadata[field] = replacement;
    server.state.lock().unwrap().objects.get_mut(&name).unwrap().bytes =
      serde_json::to_vec(&metadata).unwrap();
    assert_eq!(download_history(&server, &id).unwrap_err(), error);
  }
  // 恢复原清单才能换发 current；另一份完全有效的清单仍不能回答此 ID 的请求。
  server.state.lock().unwrap().objects.get_mut(&name).unwrap().bytes =
    serde_json::to_vec(&original).unwrap();
  let other = upload(&server, "other").unwrap();
  {
    let mut state = server.state.lock().unwrap();
    let wrong_manifest =
      state.objects[&format!("teyvatguide-sync-{other}.manifest.json")].bytes.clone();
    state.objects.get_mut(&name).unwrap().bytes = wrong_manifest;
  }
  assert_eq!(download_history(&server, &id).unwrap_err(), INVALID_METADATA);
  assert_eq!(download(&server).unwrap(), "other");
}

/// 认证和重定向时只返回脱敏错误，且不跟随跳转。
///
/// @since Beta v0.14.2
#[test]
fn errors_are_redacted_and_redirects_are_not_followed() {
  let server = FakeServer::new();
  server.state.lock().unwrap().status_override = Some(401);
  let error = download(&server).unwrap_err();
  assert_eq!(error, AUTH);
  for secret in ["user", "secret", "private-response", &server.url()] {
    assert!(!error.contains(secret));
  }
  {
    let mut state = server.state.lock().unwrap();
    state.status_override = Some(302);
    state.request_count = 0;
  }
  assert_eq!(download(&server).unwrap_err(), REDIRECT);
  assert_eq!(server.state.lock().unwrap().request_count, 1);
}

/// 合成一个只包含目标根集合的完整 WebDAV 目录响应。
///
/// @since Beta v0.14.2
fn valid_directory_listing() -> Vec<u8> {
  br#"<?xml version="1.0" encoding="utf-8"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#.to_vec()
}

/// 目录名只解码用于展示；点击和继续浏览时保留服务端使用的原始路径段。
/// @since Beta v0.14.2
#[test]
fn browse_preserves_server_directory_segments() {
  let server = FakeServer::new();
  let root = String::from_utf8(valid_directory_listing()).unwrap();
  let segments = [
    "Team+One",
    "Team%2BOne",
    "foo@example.com",
    "foo%40example.com",
    "a%2bb",
    "%e7%9b%ae%e5%bd%95",
  ];
  for segment in segments {
    let child = format!("/dav/{segment}/");
    let response = format!(
      "<d:response><d:href>{child}</d:href><d:propstat><d:prop>
        <d:resourcetype><d:collection/></d:resourcetype></d:prop>
        <d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"
    );
    let xml = root.replace("</d:multistatus>", &format!("{response}</d:multistatus>"));
    server.state.lock().unwrap().directory_body = Some(xml.into_bytes());
    let listed =
      run(list_directories(&server.url(), "user".into(), "secret".into(), false, true)).unwrap();
    assert_eq!(listed, [segment]);
    server.state.lock().unwrap().directory_body = Some(root.replace("/dav/", &child).into_bytes());
    let address = format!("{}{}/", server.url(), listed[0]);
    run(test_connection(&address, "user".into(), "secret".into(), false, true)).unwrap();
    assert_eq!(server.state.lock().unwrap().requests.last().unwrap().1, child);
  }
}

/// 特殊目录的显示兼容不应改变同步文件名匹配或放宽直接子项约束。
/// @since Beta v0.14.2
#[test]
fn directory_segments_still_require_direct_children_and_exact_sync_filenames() {
  let base = url::Url::parse("https://example.invalid/dav/").unwrap();
  let root = String::from_utf8(valid_directory_listing()).unwrap();
  let parse = |href: &str| {
    let entry = format!(
      "<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:resourcetype/></d:prop>
        <d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"
    );
    let xml = root.replace("</d:multistatus>", &format!("{entry}</d:multistatus>"));
    listing::parse_directory_listing(&base, xml.as_bytes())
  };
  for href in ["/dav/a/b", "/dav/a%2fb", "/dav/a%252fb", "/dav/%2e%2e", "/dav/%ff", "/other/a"] {
    assert!(parse(href).is_err(), "{href}");
  }
  let alias =
    parse("/dav/%74eyvatguide-sync-00000000-0000-4000-8000-000000000001.manifest.json").unwrap();
  assert!(listing::recognized_history_ids(&alias.entries, None).is_empty());
  assert!(transport::unique_filename_id(&alias.entries[0].name).is_none());
}

/// RFC 4918 允许三个层级附带说明。说明不能替代目录字段，也不能加入新的响应。
/// @since Beta v0.14.2
#[test]
fn directory_descriptions_accept_text_without_relaxing_structure() {
  let base = url::Url::parse("https://example.invalid/dav/").unwrap();
  let xml = String::from_utf8(valid_directory_listing()).unwrap();
  let parse = |body: &str| listing::parse_directory_listing(&base, body.as_bytes());
  let mut combined = xml.clone();
  for end in ["</d:multistatus>", "</d:response>", "</d:propstat>"] {
    let note = "<d:responsedescription>OK &amp; <![CDATA[<extra/>]]></d:responsedescription>";
    combined = combined.replace(end, &format!("{note}{end}"));
    let empty = xml.replace(end, &format!("<d:responsedescription/>{end}"));
    assert!(parse(&empty).unwrap().entries.is_empty());
    for invalid in [
      format!("{note}{note}"),
      "<d:responsedescription><d:href>/dav/</d:href></d:responsedescription>".to_owned(),
      "<x:responsedescription xmlns:x='urn:other'/>".to_owned(),
    ] {
      assert!(parse(&xml.replace(end, &format!("{invalid}{end}"))).is_err());
    }
  }
  assert!(parse(&combined).unwrap().entries.is_empty());
  for invalid in [
    combined.replace("<d:href>/dav/</d:href>", ""),
    combined.replace("/dav/", "/other/"),
    combined.replace("200 OK", "403 Forbidden"),
    combined.replace("<d:collection/>", ""),
  ] {
    assert!(parse(&invalid).is_err());
  }
}

/// 只读连接测试区分成功、未允许的 HTTP 和认证失败，且不写入远程对象。
///
/// @since Beta v0.14.2
#[test]
fn connection_test_is_read_only_and_reports_auth_errors() {
  let server = FakeServer::new();
  server.state.lock().unwrap().directory_body = Some(valid_directory_listing());
  let address = server.url();
  assert!(run(test_connection(&address, "user".into(), "secret".into(), false, true)).is_ok());
  assert_eq!(
    run(test_connection(&address, "user".into(), "secret".into(), false, false)).unwrap_err(),
    INSECURE_HTTP
  );
  server.state.lock().unwrap().status_override = Some(401);
  assert_eq!(
    run(test_connection(&address, "user".into(), "secret".into(), false, true)).unwrap_err(),
    AUTH
  );
  let state = server.state.lock().unwrap();
  assert_eq!(state.request_count, 2);
  assert!(state.saw_authenticated_directory_probe);
  assert!(state.requests.iter().all(|(method, _)| method == "PROPFIND"));
  assert!(state.objects.is_empty());
}

/// 连接测试不能将 405/501 或错误目录列表当作成功，且只发送 Depth 0 的 PROPFIND。
///
/// @since Beta v0.14.2
#[test]
fn connection_test_requires_a_valid_root_collection_listing() {
  for status in [405, 501] {
    let server = FakeServer::new();
    server.state.lock().unwrap().directory_status = Some(status);
    let error =
      run(test_connection(&server.url(), "user".into(), "wrong-password".into(), false, true))
        .unwrap_err();
    assert_eq!(error, DIRECTORY_UNSUPPORTED);
    let state = server.state.lock().unwrap();
    assert_eq!(state.request_count, 1);
    assert!(state.requests.iter().all(|(method, _)| method == "PROPFIND"));
    assert!(!state.saw_authenticated_directory_probe);
    assert!(state.objects.is_empty());
  }

  for body in [
    br#"<d:response xmlns:d="DAV:"><d:href>/dav/</d:href></d:response>"#.to_vec(),
    br#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/dav/</d:href><d:propstat><d:prop><d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#.to_vec(),
    br#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/other/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#.to_vec(),
    vec![b'x'; MAX_DIRECTORY_RESPONSE_BYTES + 1],
  ] {
    let server = FakeServer::new();
    server.state.lock().unwrap().directory_body = Some(body);
    assert_eq!(
      run(test_connection(&server.url(), "user".into(), "secret".into(), false, true)).unwrap_err(),
      DIRECTORY_UNSUPPORTED
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.request_count, 1);
    assert!(state.saw_authenticated_directory_probe);
    assert!(state.requests.iter().all(|(method, _)| method == "PROPFIND"));
    assert!(state.objects.is_empty());
  }
}

/// 连接测试把认证、目录不存在和重定向响应映射为固定错误。
///
/// @since Beta v0.14.2
#[test]
fn connection_test_maps_directory_status_errors_without_writes() {
  for (status, expected) in [
    (401, AUTH),
    (403, AUTH),
    (404, DIRECTORY_NOT_FOUND),
    (410, DIRECTORY_NOT_FOUND),
    (302, REDIRECT),
  ] {
    let server = FakeServer::new();
    server.state.lock().unwrap().directory_status = Some(status);
    assert_eq!(
      run(test_connection(&server.url(), "user".into(), "secret".into(), false, true)).unwrap_err(),
      expected
    );
    let state = server.state.lock().unwrap();
    assert_eq!(state.request_count, 1);
    assert!(state.saw_authenticated_directory_probe);
    assert!(state.requests.iter().all(|(method, _)| method == "PROPFIND"));
    assert!(state.objects.is_empty());
  }
}

/// 即使响应不声明 Content-Length，也要按实际流量检查上限。
///
/// @since Beta v0.14.2
#[test]
fn response_limits_cover_declared_close_delimited_and_chunked_bodies() {
  let server = FakeServer::new();
  upload(&server, "original").unwrap();
  for framing in [ResponseFraming::CloseDelimited, ResponseFraming::Chunked] {
    server.state.lock().unwrap().current_framing = framing;
    assert_eq!(download(&server).unwrap(), "original");
  }
  server.state.lock().unwrap().objects.get_mut(CURRENT_FILE).unwrap().bytes =
    vec![b'x'; MAX_METADATA_BYTES + 1];
  for framing in
    [ResponseFraming::ContentLength, ResponseFraming::CloseDelimited, ResponseFraming::Chunked]
  {
    server.state.lock().unwrap().current_framing = framing;
    assert_eq!(download(&server).unwrap_err(), RESPONSE_TOO_LARGE);
  }
}

/// 本地连接参数不合法时，既不发送请求也不轮询导出。
///
/// @since Beta v0.14.2
#[test]
fn invalid_upload_connection_does_not_poll_snapshot_loader() {
  let server = FakeServer::new();
  let http_address = server.url();
  for (address, error) in [("invalid-url", INVALID_URL), (http_address.as_str(), INSECURE_HTTP)] {
    assert_eq!(
      run(upload_snapshot(
        address,
        "user".into(),
        "secret".into(),
        false,
        false,
        unexpected_snapshot_loader(),
      ))
      .unwrap_err(),
      error
    );
  }
  assert_eq!(server.state.lock().unwrap().request_count, 0);
}

/// current 读取失败时不检查目录也不轮询导出，并且只返回脱敏错误。
///
/// @since Beta v0.14.2
#[test]
fn current_request_failure_does_not_poll_snapshot_loader() {
  for (status, expected) in [(None, NETWORK), (Some(401), AUTH), (Some(403), AUTH)] {
    let server = FakeServer::new();
    {
      let mut state = server.state.lock().unwrap();
      state.status_override = status;
      state.disconnect_current_get = status.is_none();
    }
    let error = run(upload_snapshot(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      unexpected_snapshot_loader(),
    ))
    .unwrap_err();
    assert_eq!(error, expected);
    let state = server.state.lock().unwrap();
    assert_eq!(state.requests, [("GET".to_string(), format!("/dav/{CURRENT_FILE}"))]);
    assert!(state.objects.is_empty());
  }
}

/// 目录探测错误不得触发导出或写入，不把响应体、地址或凭证带入错误。
///
/// @since Beta v0.14.2
#[test]
fn directory_probe_failure_does_not_poll_snapshot_loader() {
  for (status, expected) in [
    (404, DIRECTORY_NOT_FOUND),
    (410, DIRECTORY_NOT_FOUND),
    (401, AUTH),
    (403, AUTH),
    (302, REDIRECT),
    (500, HTTP_ERROR),
  ] {
    let server = FakeServer::new();
    server.state.lock().unwrap().directory_status = Some(status);
    let address = format!("http://{}/dav", server.address);
    let error = run(upload_snapshot(
      &address,
      "user".into(),
      "secret".into(),
      false,
      true,
      unexpected_snapshot_loader(),
    ))
    .unwrap_err();
    assert_eq!(error, expected);
    for private in [address.as_str(), "user", "secret", "private-response"] {
      assert!(!error.contains(private));
    }
    let state = server.state.lock().unwrap();
    assert_eq!(
      state.requests,
      [
        ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
        ("PROPFIND".to_string(), "/dav/".to_string()),
      ]
    );
    assert!(state.saw_authenticated_directory_probe);
    assert!(state.objects.is_empty());
  }
}

/// 首次发布允许 207 和明确未实现的状态，但不在导出成功前执行写入探针。
///
/// @since Beta v0.14.2
#[test]
fn first_publish_loader_failure_leaves_remote_untouched() {
  const EXPORT_ERROR: &str = "SYNC_INVALID：合成导出错误";
  for status in [207, 405, 501] {
    let server = FakeServer::new();
    server.state.lock().unwrap().directory_status = Some(status);
    let error =
      run(upload_snapshot(&server.url(), "user".into(), "secret".into(), false, true, async {
        assert_eq!(server.state.lock().unwrap().request_count, 2);
        Err(EXPORT_ERROR.to_string())
      }))
      .unwrap_err();
    assert_eq!(error, EXPORT_ERROR);
    let state = server.state.lock().unwrap();
    assert_eq!(
      state.requests,
      [
        ("GET".to_string(), format!("/dav/{CURRENT_FILE}")),
        ("PROPFIND".to_string(), "/dav/".to_string()),
      ]
    );
    assert!(state.saw_authenticated_directory_probe);
    assert!(state.objects.is_empty());
  }
}

/// 独立清单不可用时保留仍可读取的 current，不导出、不写入。
/// @since Beta v0.14.2
#[test]
fn preflight_protects_current_when_its_history_is_missing_or_unusable() {
  for damage in ["missing", "malformed", "mismatch", "oversized"] {
    let server = FakeServer::new();
    let id = upload(&server, "only current is usable").unwrap();
    let manifest = format!("teyvatguide-sync-{id}.manifest.json");
    let (pointer, revision, object_count) = {
      let mut state = server.state.lock().unwrap();
      let mut history = state.objects.remove(&manifest).unwrap();
      let replacement = match damage {
        "missing" => None,
        "malformed" => Some(b"{".to_vec()),
        "mismatch" => {
          let mut metadata: serde_json::Value = serde_json::from_slice(&history.bytes).unwrap();
          metadata["sha256"] = serde_json::json!("0".repeat(64));
          Some(serde_json::to_vec(&metadata).unwrap())
        }
        "oversized" => Some(vec![b'x'; MAX_METADATA_BYTES + 1]),
        _ => unreachable!(),
      };
      if let Some(replacement) = replacement {
        history.bytes = replacement;
        state.objects.insert(manifest, history);
      }
      state.requests.clear();
      (state.objects[CURRENT_FILE].bytes.clone(), state.next_revision, state.objects.len())
    };
    assert_eq!(download(&server).unwrap(), "only current is usable");
    let error = run(upload_snapshot(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      unexpected_snapshot_loader(),
    ))
    .unwrap_err();
    assert!(error.starts_with("WEBDAV_HISTORY_UNSAFE："), "{damage}: {error}");
    let state = server.state.lock().unwrap();
    assert_eq!(state.objects[CURRENT_FILE].bytes, pointer);
    assert_eq!((state.next_revision, state.objects.len()), (revision, object_count));
    assert!(state.requests.iter().all(|(method, _)| method == "GET"));
  }
}

/// 已有 current 只预检一次，发布必须使用导出前读到的 ETag。
///
/// @since Beta v0.14.2
#[test]
fn existing_current_uses_etag_from_before_snapshot_loader() {
  let server = FakeServer::new();
  let old_id = upload(&server, "old").unwrap();
  server.state.lock().unwrap().requests.clear();
  let current_path = format!("/dav/{CURRENT_FILE}");
  let snapshot_path = format!("/dav/teyvatguide-sync-{old_id}.json");
  let manifest_path = format!("/dav/teyvatguide-sync-{old_id}.manifest.json");
  let address = server.url();
  let result = run(upload_snapshot(&address, "user".into(), "secret".into(), false, true, async {
    let mut state = server.state.lock().unwrap();
    assert_eq!(
      state.requests,
      [
        ("GET".to_string(), current_path.clone()),
        ("GET".to_string(), snapshot_path),
        ("GET".to_string(), manifest_path),
      ]
    );
    state.next_revision += 1;
    let revision = state.next_revision;
    state.objects.get_mut(CURRENT_FILE).unwrap().revision = revision;
    Ok(transport_fixture("new"))
  }));
  assert_recoverable_publish(
    &server,
    serde_json::to_value(result.unwrap()).unwrap(),
    "conflict",
    "new",
  );
  let state = server.state.lock().unwrap();
  assert_eq!(
    state.requests.iter().filter(|(method, path)| method == "GET" && path == &current_path).count(),
    1
  );
  assert!(!state.requests.iter().any(|(method, _)| method == "PROPFIND"));
}

/// 输入超过上限时在只读预检之后、任何写入之前失败，不截断数据。
///
/// @since Beta v0.14.2
#[test]
fn snapshot_size_limit_is_enforced_before_writes() {
  let server = FakeServer::new();
  let too_large = "x".repeat(MAX_SNAPSHOT_BYTES + 1);
  assert_eq!(upload_json(&server, &too_large).unwrap_err(), TOO_LARGE);
  let state = server.state.lock().unwrap();
  assert_eq!(state.request_count, 2);
  assert!(state.objects.is_empty());
}

/// 在兼容模式中直接调用正式目录入口。
/// @since Beta v0.14.2
fn scan_compat(server: &FakeServer) -> DirectoryScan {
  run(scan_directory(&server.url(), "user".into(), "secret".into(), false, true, true)).unwrap()
}

/// 两次追加使用不同 ID，旧文件不变，完全不依赖条件头、ETag、探针或 current。
/// @since Beta v0.14.2
#[test]
fn compatibility_appends_verified_history_without_conditions_or_current() {
  for (omit, weak, ignore) in
    [(true, false, false), (false, true, false), (false, false, true), (true, false, true)]
  {
    let server = FakeServer::new();
    {
      let mut state = server.state.lock().unwrap();
      state.omit_etag = omit;
      state.weak_etag = weak;
      state.ignore_conditions = ignore;
    }
    refresh_listing(&server);
    let empty = scan_compat(&server);
    assert!(!empty.can_pull && empty.history_ids.is_empty());
    let first = publish_record(&server, empty.publish_expectation.unwrap(), "1").unwrap();
    assert!(first.historical_verified && !first.current_confirmed && first.current_issue.is_none());
    assert_eq!(serde_json::to_value(&first).unwrap()["historyOnly"], true);
    let previous = server.state.lock().unwrap().objects.clone();
    assert_eq!(previous.len(), 2);
    refresh_listing(&server);
    let history = scan_compat(&server);
    assert!(!history.can_pull && history.snapshot_id.is_none());
    assert_eq!(history.history_ids, [first.snapshot_id.clone()]);
    assert!(scan(&server).publish_expectation.is_none());
    let second = publish_record(&server, history.publish_expectation.unwrap(), "1").unwrap();
    assert_ne!(second.snapshot_id, first.snapshot_id);
    assert!(
      server
        .state
        .lock()
        .unwrap()
        .requests
        .iter()
        .all(|(m, p)| m != "PUT" || !p.contains("current"))
    );
    refresh_listing(&server);
    let scan = scan_compat(&server);
    assert_eq!(scan.history_ids.len(), 2);
    assert_eq!(scan.publish_expectation, Some(PublishExpectation::Append {}));
    let first_download = run(download_snapshot_with_source(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      Some(first.snapshot_id.clone()),
      true,
    ))
    .unwrap();
    assert!(first_download.source.matches(&first.snapshot_id, &first.sha256));
    let rows = run(snapshot_summaries(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      vec![second.snapshot_id],
      true,
      true,
    ))
    .unwrap();
    assert_eq!(rows[0].counts.as_ref().unwrap().gacha_records, 1);
    let state = server.state.lock().unwrap();
    assert_eq!(state.conditional_puts, 0);
    assert_eq!((state.objects.len(), state.next_revision), (4, 4));
    assert!(state.objects.keys().all(|name| transport::unique_filename_id(name).is_some()));
    for (name, old) in previous {
      assert_eq!(state.objects[&name].bytes, old.bytes);
      assert_eq!(state.objects[&name].revision, old.revision);
    }
  }
}

/// 兼容模式的历史清单不可回退到 current，且未提供 ID 时不自动选择记录。
/// @since Beta v0.14.2
#[test]
fn compatibility_requires_a_standalone_manifest() {
  let server = FakeServer::new();
  let id = upload(&server, "standard").unwrap();
  let manifest = format!("teyvatguide-sync-{id}.manifest.json");
  {
    let mut state = server.state.lock().unwrap();
    state.objects.remove(&manifest);
    state.requests.clear();
  }
  for (selection, error) in [(Some(id.clone()), HISTORY_NOT_FOUND), (None, INVALID_SNAPSHOT_ID)] {
    let result = run(download_snapshot_with_source(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      selection,
      true,
    ));
    assert_eq!(result.err().as_deref(), Some(error));
  }
  assert_eq!(
    server.state.lock().unwrap().requests,
    [("GET".to_owned(), format!("/dav/{manifest}"))]
  );
}

/// 兼容目录必须在操作时重新检查，不能把混合目录、探针或不完整列表视作空目录。
/// @since Beta v0.14.2
#[test]
fn compatibility_blocks_ambiguous_directories_before_put() {
  for extra in [Some(CURRENT_FILE), Some(initial::PROBE_FILE), Some("other.json"), None] {
    let server = FakeServer::new();
    refresh_listing(&server);
    let old = scan_compat(&server).publish_expectation.unwrap();
    if let Some(name) = extra {
      server
        .state
        .lock()
        .unwrap()
        .objects
        .insert(name.into(), Object { bytes: vec![], revision: 1 });
      refresh_listing(&server);
    } else {
      server.state.lock().unwrap().directory_body = Some(b"invalid xml".to_vec());
    }
    assert!(scan_compat(&server).publish_expectation.is_none());
    assert_eq!(publish_record(&server, old, "1").unwrap_err(), DIRECTORY_CHANGED);
    assert!(server.state.lock().unwrap().requests.iter().all(|(m, _)| m != "PUT"));
  }
}

/// 目录缓存仍报告空目录时，直接可读的标准指针或探针也必须阻止追加。
/// @since Beta v0.14.2
#[test]
fn compatibility_checks_standard_files_even_when_listing_is_stale() {
  for marker in [CURRENT_FILE, initial::PROBE_FILE] {
    let server = FakeServer::new();
    refresh_listing(&server);
    let allowed = scan_compat(&server).publish_expectation.unwrap();
    let mut state = server.state.lock().unwrap();
    state.objects.insert(marker.into(), Object { bytes: b"occupied".to_vec(), revision: 1 });
    drop(state);
    let scan = scan_compat(&server);
    assert!(matches!(scan.kind, DirectoryScanKind::Foreign));
    assert!(scan.publish_expectation.is_none());
    assert_eq!(publish_record(&server, allowed, "1").unwrap_err(), DIRECTORY_CHANGED);
    let state = server.state.lock().unwrap();
    assert!(state.requests.iter().all(|(method, _)| method != "PUT"));
    assert_eq!(state.objects[marker].bytes, b"occupied");
  }
}

/// 标准文件读取受限不能阻断已列出的独立历史。每个标记的失败都必须关闭追加。
/// @since Beta v0.14.2
#[test]
fn compatibility_keeps_history_readable_when_marker_checks_fail() {
  let server = FakeServer::new();
  refresh_listing(&server);
  let published = publish_record(&server, PublishExpectation::Append {}, "1").unwrap();
  refresh_listing(&server);
  for marker in [CURRENT_FILE, initial::PROBE_FILE] {
    server.state.lock().unwrap().get_status_override = Some((marker.into(), 403));
    let scan = scan_compat(&server);
    assert!(scan.history_listed && !scan.can_pull && scan.publish_expectation.is_none());
    assert_eq!(scan.history_ids, [published.snapshot_id.clone()]);
    let pulled = run(download_snapshot_with_source(
      &server.url(),
      "user".into(),
      "secret".into(),
      false,
      true,
      Some(published.snapshot_id.clone()),
      true,
    ))
    .unwrap();
    assert!(pulled.source.matches(&published.snapshot_id, &published.sha256));
    assert_eq!(publish_record(&server, PublishExpectation::Append {}, "2").unwrap_err(), AUTH);
  }
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
}

/// 仅额外读取弱标签超时时，初始指针仍须通过快照和清单校验，不能用来上传。
/// @since Beta v0.14.2
#[test]
fn standard_scan_keeps_validated_current_when_etag_reread_times_out() {
  let server = FakeServer::new();
  refresh_listing(&server);
  let published = publish_record(&server, PublishExpectation::Empty, "1").unwrap();
  refresh_listing(&server);
  {
    let mut state = server.state.lock().unwrap();
    state.weak_etag = true;
    state.slow_current_reread = true;
  }
  let result = scan(&server);
  assert!(result.can_pull && result.history_verified && result.publish_expectation.is_none());
  assert_eq!(result.snapshot_sha256, Some(published.sha256));
  assert_eq!(result.history_ids, [published.snapshot_id]);
  let state = server.state.lock().unwrap();
  assert!(state.requests.iter().all(|(method, _)| method != "PUT"));
  assert_eq!(
    state.requests.iter().filter(|(m, p)| m == "GET" && p.ends_with(CURRENT_FILE)).count(),
    2
  );
}

/// 当前指针缺失时，枚举受限或探针不可读只禁止上传，不阻断已知历史快照的恢复。
/// @since Beta v0.14.2
#[test]
fn standard_scan_keeps_readable_history_without_current() {
  for deny_listing in [true, false] {
    let server = FakeServer::new();
    refresh_listing(&server);
    let published = publish_record(&server, PublishExpectation::Empty, "1").unwrap();
    {
      let mut state = server.state.lock().unwrap();
      state.objects.remove(CURRENT_FILE);
      state.saw_authenticated_directory_probe = false;
      if deny_listing {
        state.children_status = Some(403);
      } else {
        state.get_status_override = Some((initial::PROBE_FILE.into(), 403));
      }
    }
    refresh_listing(&server);
    let result = scan(&server);
    assert!(!result.can_pull && result.publish_expectation.is_none());
    if deny_listing {
      assert!(matches!(result.kind, DirectoryScanKind::Unverified));
      assert!(!result.history_listed && result.history_ids.is_empty());
      assert!(server.state.lock().unwrap().saw_authenticated_directory_probe);
    } else {
      assert!(matches!(result.kind, DirectoryScanKind::History));
      assert!(result.history_listed);
      assert_eq!(result.history_ids, [published.snapshot_id.as_str()]);
    }
    let recovered = download_json(&server, Some(&published.snapshot_id)).unwrap();
    assert_eq!(digest(recovered.as_bytes()), published.sha256);
    assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
  }
}

/// 标准模式无法读取目标目录本身或遭遇认证失败时，仍拒绝进入只读恢复状态。
/// @since Beta v0.14.2
#[test]
fn standard_scan_rejects_unreadable_root_and_children_authentication() {
  for (children, root) in [(403, 403), (401, 207)] {
    let server = FakeServer::new();
    refresh_listing(&server);
    {
      let mut state = server.state.lock().unwrap();
      state.children_status = Some(children);
      state.directory_status = Some(root);
    }
    let result =
      run(scan_directory(&server.url(), "user".into(), "secret".into(), false, true, false));
    assert_eq!(result.unwrap_err(), AUTH);
  }
}

/// 正式发布不能采用扫描的超时回退，导出前即应中止。
/// @since Beta v0.14.2
#[test]
fn standard_publish_still_rejects_weak_etag_reread_timeout() {
  let server = FakeServer::new();
  refresh_listing(&server);
  publish_record(&server, PublishExpectation::Empty, "1").unwrap();
  refresh_listing(&server);
  let expectation = scan(&server).publish_expectation.unwrap();
  {
    let mut state = server.state.lock().unwrap();
    state.requests.clear();
    state.weak_etag = true;
    state.slow_current_reread = true;
  }
  assert_eq!(publish_record(&server, expectation, "2").unwrap_err(), TIMEOUT);
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method == "GET"));
}

/// 两种模式共用浏览入口，只对无权枚举子项的用户提示手动输入，401 仍须拒绝。
/// @since Beta v0.14.2
#[test]
fn browse_distinguishes_forbidden_listing_from_authentication() {
  let server = FakeServer::new();
  let browse = |status| {
    server.state.lock().unwrap().children_status = Some(status);
    run(list_directories(&server.url(), "user".into(), "secret".into(), false, true)).unwrap_err()
  };
  assert!(browse(403).starts_with("WEBDAV_LIST_FORBIDDEN："));
  assert_eq!(browse(401), AUTH);
}

/// 标准文件探测的异常响应不能视为 404，失败时不得发出 PUT。
/// @since Beta v0.14.2
#[test]
fn compatibility_requires_definite_absence_of_standard_files() {
  for (status, error) in [(401, AUTH), (403, AUTH), (302, REDIRECT), (500, HTTP_ERROR)] {
    let server = FakeServer::new();
    refresh_listing(&server);
    server.state.lock().unwrap().get_status_override = Some((initial::PROBE_FILE.into(), status));
    assert_eq!(publish_record(&server, PublishExpectation::Append {}, "1").unwrap_err(), error);
    assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
  }
}

/// 无权枚举时只开放按 ID 读取，并在实际选中的目录重新确认访问权限。
/// @since Beta v0.14.2
#[test]
fn compatibility_allows_manual_history_when_only_listing_is_forbidden() {
  let server = FakeServer::new();
  refresh_listing(&server);
  let id = publish_record(&server, PublishExpectation::Append {}, "1").unwrap().snapshot_id;
  {
    let mut state = server.state.lock().unwrap();
    state.children_status = Some(403);
    state.requests.clear();
  }
  let scan = scan_compat(&server);
  assert!(matches!(scan.kind, DirectoryScanKind::Unverified));
  assert!(!scan.history_listed && !scan.can_pull && scan.publish_expectation.is_none());
  assert!(server.state.lock().unwrap().saw_authenticated_directory_probe);
  assert_eq!(
    publish_record(&server, PublishExpectation::Append {}, "2").unwrap_err(),
    DIRECTORY_CHANGED
  );
  let pulled = run(download_snapshot_with_source(
    &server.url(),
    "user".into(),
    "secret".into(),
    false,
    true,
    Some(id.clone()),
    true,
  ))
  .unwrap();
  assert_eq!(pulled.source.snapshot_id, id);
  assert!(server.state.lock().unwrap().requests.iter().all(|(method, _)| method != "PUT"));
}

/// 401、目标目录本身不可访问和无效的 Depth 0 响应均不能作为只读授权。
/// @since Beta v0.14.2
#[test]
fn compatibility_never_treats_failed_auth_or_invalid_directory_as_readable() {
  for (children, root, error) in [
    (401, 207, AUTH),
    (403, 403, AUTH),
    (403, 404, DIRECTORY_NOT_FOUND),
    (403, 405, DIRECTORY_UNSUPPORTED),
  ] {
    let server = FakeServer::new();
    refresh_listing(&server);
    {
      let mut state = server.state.lock().unwrap();
      state.children_status = Some(children);
      state.directory_status = Some(root);
    }
    let result =
      run(scan_directory(&server.url(), "user".into(), "secret".into(), false, true, true));
    assert_eq!(result.unwrap_err(), error);
    let state = server.state.lock().unwrap();
    assert_eq!(state.requests.len(), if children == 401 { 1 } else { 2 });
    assert!(state.requests.iter().all(|(method, _)| method == "PROPFIND"));
  }
}

/// 不覆盖同名清单。损坏的数据不能发布清单，损坏的清单不能报告成功。
/// @since Beta v0.14.2
#[test]
fn compatibility_rejects_collisions_and_corrupt_readback() {
  for (snapshot, manifest, collision, puts) in
    [(false, false, true, 0), (true, false, false, 1), (false, true, false, 2)]
  {
    let server = FakeServer::new();
    refresh_listing(&server);
    {
      let mut state = server.state.lock().unwrap();
      state.damage_snapshot_write = snapshot;
      state.damage_manifest_write = manifest;
      state.existing_manifest = collision;
    }
    let result = publish_record(&server, PublishExpectation::Append {}, "1");
    assert_eq!(result.unwrap_err(), if collision { OBJECT_EXISTS } else { INTEGRITY });
    let state = server.state.lock().unwrap();
    assert_eq!(state.next_revision, puts);
    assert!(!state.objects.contains_key(CURRENT_FILE));
  }
}

/// 两次条件拒绝共用一次读回，任一请求实际改写探针都不能发布。
/// @since Beta v0.14.2
#[test]
fn rejected_probe_writes_must_leave_the_original_bytes() {
  for target in [PutTarget::DuplicateNoneMatch, PutTarget::StaleIfMatch] {
    let server = FakeServer::new();
    server.state.lock().unwrap().put_status_override = Some((target, 412));
    assert_eq!(upload(&server, "stop").unwrap_err(), UNSUPPORTED);
    let state = server.state.lock().unwrap();
    assert_eq!(state.objects.len(), 1);
    assert!(state.objects.contains_key(initial::PROBE_FILE));
  }
}

/// 按向导路径记录请求预算。只在写入前做一次完整目录复检，仍保留发布后读回。
/// @since Beta v0.14.2
#[test]
fn publish_request_budget_preserves_readback_and_deduplication() {
  for compat in [false, true] {
    let server = FakeServer::new();
    for (index, id) in ["1", "2", "2"].into_iter().enumerate() {
      refresh_listing(&server);
      let scan = if compat { scan_compat(&server) } else { scan(&server) };
      server.state.lock().unwrap().requests.clear();
      let outcome = publish_record(&server, scan.publish_expectation.unwrap(), id).unwrap();
      let state = server.state.lock().unwrap();
      let expected = if compat { 10 } else { [17, 15, 4][index] };
      assert_eq!(state.requests.len(), expected, "compat={compat}, upload={index}");
      if !compat && index == 2 {
        assert_eq!(outcome.unchanged, Some(true));
        assert!(state.requests.iter().all(|(method, _)| method == "GET"));
      } else {
        let path = format!("/dav/teyvatguide-sync-{}", outcome.snapshot_id);
        for suffix in [".json", ".manifest.json"] {
          let file = format!("{path}{suffix}");
          let written = state.requests.iter().position(|(m, p)| m == "PUT" && *p == file).unwrap();
          assert!(state.requests[written + 1..].iter().any(|(m, p)| m == "GET" && *p == file));
        }
      }
    }
  }
}

/// 标准模式只重读短暂弱标签，保留各次条件写入且不重发 current。
/// @since Beta v0.14.2
#[test]
fn standard_waits_for_strong_etag_without_replaying_puts() {
  let server = FakeServer::new();
  server.state.lock().unwrap().weak_after_put = true;
  let first = upload(&server, "first").unwrap();
  let second = upload(&server, "second").unwrap();
  assert_ne!(first, second);
  assert_eq!(download(&server).unwrap(), "second");
  let state = server.state.lock().unwrap();
  assert_eq!(state.conditional_puts, 13);
  assert_eq!(
    state.requests.iter().filter(|(m, p)| m == "PUT" && p.ends_with(CURRENT_FILE)).count(),
    2
  );
}

/// 标准模式等待强 ETag 期间若内容变化，不能沿用新读到的标签写入。
/// @since Beta v0.14.2
#[test]
fn weak_etag_retry_rejects_changed_probe() {
  let server = FakeServer::new();
  {
    let mut state = server.state.lock().unwrap();
    state.weak_after_put = true;
    state.change_weak_body = true;
  }
  assert_eq!(upload(&server, "stop").unwrap_err(), UNSUPPORTED);
  let state = server.state.lock().unwrap();
  assert_eq!(state.conditional_puts, 1);
  assert_eq!(state.objects.len(), 1);
}
