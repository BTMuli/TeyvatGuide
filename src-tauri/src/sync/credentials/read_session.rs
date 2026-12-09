//! 短期凭据读取会话，只在 Rust 内存中缓存已解锁的密码。
//! @since Beta v0.14.2

use super::CredentialResult;
use super::{CredentialIdentity, MISSING, load_saved, metadata_for_target};
use std::time::{Duration, Instant, SystemTime};
use std::{
  collections::HashMap,
  sync::{
    Mutex, MutexGuard, OnceLock,
    atomic::{AtomicU64, Ordering},
  },
};
use uuid::Uuid;
use zeroize::Zeroizing;

const CACHE_TTL: Duration = Duration::from_secs(3 * 60);
const SESSION_INVALID: &str = "WEBDAV_CREDENTIAL_SESSION：凭据读取会话已失效，请重新开始同步向导";

/// 单个 service 最多只有一个活动读取会话；密码仅保存在这里的一份缓存副本中。
/// @since Beta v0.14.2
struct Session {
  token: String,
  generation: u64,
  cache: Option<CachedCredential>,
}

/// 读取会话的短期密码缓存及固定过期时间。
/// @since Beta v0.14.2
struct CachedCredential {
  identity: CredentialIdentity,
  password: Zeroizing<String>,
  deadline: Instant,
  unlocked_at: SystemTime,
}

/// 查看会话时只复制非秘密身份，不复制缓存密码。
/// @since Beta v0.14.2
enum SessionSnapshot {
  Empty { generation: u64 },
  Cached { generation: u64, identity: CredentialIdentity },
}

/// native 解锁结果的 Rust-only ticket，交回网络请求前须再次核对 session generation/deadline。
/// @since Beta v0.14.2
pub(crate) struct ReadSessionPassword {
  password: Zeroizing<String>,
  generation: u64,
  deadline: Instant,
  unlocked_at: SystemTime,
}

static SESSIONS: OnceLock<Mutex<HashMap<String, Session>>> = OnceLock::new();
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// 取得全局会话状态锁；锁只保护短暂的内存状态操作。
/// @since Beta v0.14.2
fn sessions() -> &'static Mutex<HashMap<String, Session>> {
  SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 在锁中读取会话状态，避免 poisoned mutex 让凭据功能失效。
/// @since Beta v0.14.2
fn lock_sessions() -> MutexGuard<'static, HashMap<String, Session>> {
  sessions().lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 分配不会依赖 service 字符串的单调 generation，供迟到的 native 读取和 timer 校验。
/// @since Beta v0.14.2
fn next_generation() -> u64 {
  NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

/// 同时以单调时钟和墙钟限制缓存，避免系统睡眠后延长凭据复用窗口。
/// @since Beta v0.14.2
fn cache_expired(cache: &CachedCredential) -> bool {
  cache.deadline <= Instant::now()
    || SystemTime::now()
      .duration_since(cache.unlocked_at)
      .map_or(true, |elapsed| elapsed >= CACHE_TTL)
}

/// 开始一个只绑定当前 service 的不透明读取会话，不访问本机密码库。
/// @since Beta v0.14.2
pub(crate) fn begin(service: &str) -> String {
  let token = Uuid::new_v4().to_string();
  lock_sessions().insert(
    service.to_owned(),
    Session { token: token.clone(), generation: next_generation(), cache: None },
  );
  token
}

/// 结束匹配的读取会话；过期或旧 token 的结束请求不会影响新会话。
/// @since Beta v0.14.2
pub(crate) fn end(service: &str, token: &str) {
  let mut sessions = lock_sessions();
  let matches = sessions.get(service).is_some_and(|session| session.token == token);
  if matches {
    sessions.remove(service);
  }
}

/// 清除当前 service 的缓存并推进 generation，保留活动 token 以便重新解锁。
/// @since Beta v0.14.2
pub(crate) fn invalidate(service: &str) {
  let mut sessions = lock_sessions();
  if let Some(session) = sessions.get_mut(service) {
    session.generation = next_generation();
    session.cache.take();
  }
}

/// 在结果交回 WebDAV 前核对 token、generation 和固定 deadline，并只复制一次请求密码。
/// @since Beta v0.14.2
pub(crate) fn finish(
  service: &str,
  token: &str,
  ticket: ReadSessionPassword,
) -> CredentialResult<String> {
  let mut sessions = lock_sessions();
  let session = sessions.get_mut(service).ok_or(SESSION_INVALID)?;
  if session.token != token || session.generation != ticket.generation {
    return Err(SESSION_INVALID);
  }
  if session.cache.as_ref().is_some_and(cache_expired) {
    session.generation = next_generation();
    session.cache.take();
    return Err(SESSION_INVALID);
  }
  let valid = session.cache.as_ref().is_some_and(|cache| {
    cache.deadline == ticket.deadline && cache.unlocked_at == ticket.unlocked_at
  });
  if !valid {
    return Err(SESSION_INVALID);
  }
  Ok(ticket.password.to_string())
}

/// 读取会话快照，同时主动清理已经到期的密码缓存。
/// @since Beta v0.14.2
fn snapshot(service: &str, token: &str) -> Result<SessionSnapshot, &'static str> {
  let mut sessions = lock_sessions();
  let session = sessions.get_mut(service).ok_or(SESSION_INVALID)?;
  if session.token != token {
    return Err(SESSION_INVALID);
  }
  let expired = session.cache.as_ref().is_some_and(cache_expired);
  if expired {
    session.generation = next_generation();
    session.cache.take();
  }
  Ok(match session.cache.as_ref() {
    Some(cache) => {
      SessionSnapshot::Cached { generation: session.generation, identity: cache.identity.clone() }
    }
    None => SessionSnapshot::Empty { generation: session.generation },
  })
}

/// 确认 native metadata 校验期间会话仍未被关闭或替换。
/// @since Beta v0.14.2
fn is_current(service: &str, token: &str, generation: u64) -> bool {
  let sessions = lock_sessions();
  sessions
    .get(service)
    .is_some_and(|session| session.token == token && session.generation == generation)
}

/// 仅在当前会话和 generation 仍匹配时清除缓存。
/// @since Beta v0.14.2
fn invalidate_current(service: &str, token: &str, generation: u64) -> bool {
  let mut sessions = lock_sessions();
  let Some(session) = sessions.get_mut(service) else {
    return false;
  };
  if session.token != token || session.generation != generation {
    return false;
  }
  session.generation = next_generation();
  session.cache.take();
  true
}

/// 在 metadata 复核完成后复制一次当前缓存密码，期间不执行 native I/O。
/// @since Beta v0.14.2
fn cached_password(
  service: &str,
  token: &str,
  generation: u64,
) -> Result<Option<ReadSessionPassword>, &'static str> {
  let mut sessions = lock_sessions();
  let session = sessions.get_mut(service).ok_or(SESSION_INVALID)?;
  if session.token != token {
    return Err(SESSION_INVALID);
  }
  if session.generation != generation {
    return Ok(None);
  }
  let expired = session.cache.as_ref().is_some_and(cache_expired);
  if expired {
    session.generation = next_generation();
    session.cache.take();
    return Ok(None);
  }
  let Some(cache) = session.cache.as_ref() else {
    return Ok(None);
  };
  let password = Zeroizing::new(cache.password.to_string());
  Ok(Some(ReadSessionPassword {
    password,
    generation,
    deadline: cache.deadline,
    unlocked_at: cache.unlocked_at,
  }))
}

/// 将已验证的 native 结果放入仍匹配的会话；迟到结果会被清零并拒绝。
/// @since Beta v0.14.2
fn store_cached(
  service: &str,
  token: &str,
  generation: u64,
  saved: super::StoredCredential,
  deadline: Instant,
  unlocked_at: SystemTime,
) -> bool {
  let mut sessions = lock_sessions();
  let Some(session) = sessions.get_mut(service) else {
    return false;
  };
  if session.token != token || session.generation != generation {
    return false;
  }
  session.cache = Some(CachedCredential {
    identity: saved.identity,
    password: saved.password,
    deadline,
    unlocked_at,
  });
  true
}

/// 为缓存设置固定过期 timer；旧 timer 必须同时匹配 token 和 generation。
/// @since Beta v0.14.2
fn schedule_expiry(service: String, token: String, generation: u64, deadline: Instant) {
  tauri::async_runtime::spawn(async move {
    tokio::time::sleep(deadline.saturating_duration_since(Instant::now())).await;
    let mut sessions = lock_sessions();
    let Some(session) = sessions.get_mut(&service) else {
      return;
    };
    if session.token != token || session.generation != generation {
      return;
    }
    let expired = session.cache.as_ref().is_some_and(cache_expired);
    if expired {
      session.generation = next_generation();
      session.cache.take();
    }
  });
}

/// 同一向导内复用已成功获取的密码，并逐次核对系统凭据身份。
/// @since Beta v0.14.2
pub(crate) fn load_for_read_session(
  service: &str,
  address: &str,
  username: &str,
  unsafe_http: bool,
  token: &str,
) -> CredentialResult<ReadSessionPassword> {
  loop {
    match snapshot(service, token)? {
      SessionSnapshot::Cached { generation, identity } => {
        let metadata = match metadata_for_target(service, address, username, unsafe_http) {
          Ok(metadata) => metadata,
          Err(error) => {
            if !is_current(service, token, generation) {
              return Err(SESSION_INVALID);
            }
            invalidate_current(service, token, generation);
            return Err(error);
          }
        };
        if metadata != identity {
          if !is_current(service, token, generation) {
            return Err(SESSION_INVALID);
          }
          invalidate_current(service, token, generation);
          return Err(MISSING);
        }
        if let Some(password) = cached_password(service, token, generation)? {
          return Ok(password);
        }
      }
      SessionSnapshot::Empty { generation } => {
        let saved = match load_saved(service, address, username, unsafe_http) {
          Ok(saved) => saved,
          Err(error) => {
            if !is_current(service, token, generation) {
              return Err(SESSION_INVALID);
            }
            return Err(error);
          }
        };
        let unlocked_at = SystemTime::now();
        let deadline = Instant::now() + CACHE_TTL;
        let returned = ReadSessionPassword {
          password: Zeroizing::new(saved.password.to_string()),
          generation,
          deadline,
          unlocked_at,
        };
        if !store_cached(service, token, generation, saved, deadline, unlocked_at) {
          return Err(SESSION_INVALID);
        }
        schedule_expiry(service.to_owned(), token.to_owned(), generation, deadline);
        return Ok(returned);
      }
    }
  }
}
