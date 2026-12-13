//! 凭据会话的内存回归，不访问系统凭据库。
//! @since Beta v0.14.2

use super::*;

/// 模拟解锁后返回的凭据，分别保留缓存和待交给异步调用方的结果。
/// @since Beta v0.14.2
fn cache_ticket(service: &str, token: &str) -> ReadSessionPassword {
  let SessionSnapshot::Empty { generation } = snapshot(service, token).unwrap() else {
    panic!("expected a new or invalidated session");
  };
  let saved = super::super::StoredCredential {
    identity: CredentialIdentity::new("https://example.test/dav".into(), "user".into(), false)
      .unwrap(),
    password: Zeroizing::new("synthetic".to_owned()),
  };
  let deadline = Instant::now() + CACHE_TTL;
  let unlocked_at = SystemTime::now();
  assert!(store_cached(service, token, generation, saved, deadline, unlocked_at));
  cached_password(service, token, generation).unwrap().unwrap()
}

/// 失效操作和异步结果都必须匹配原 token 及版本，不得污染再次解锁或替换后的会话。
/// @since Beta v0.14.2
#[test]
fn stale_errors_and_tickets_cannot_affect_current_session() {
  let service = "test-session-generation";
  let token = begin(service);
  let old = cache_ticket(service, &token);
  let previous = old.generation;
  invalidate_current(service, &token, previous).unwrap();
  let current = cache_ticket(service, &token);
  assert_eq!(invalidate_current(service, &token, previous), Err(SESSION_INVALID));
  assert_eq!(finish(service, &token, old), Err(SESSION_INVALID));
  assert_eq!(finish(service, &token, current).unwrap(), "synthetic");

  let replacement = begin(service);
  let ticket = cache_ticket(service, &replacement);
  assert_eq!(invalidate_current(service, &token, ticket.generation), Err(SESSION_INVALID));
  assert_eq!(finish(service, &replacement, ticket).unwrap(), "synthetic");
  end(service, &replacement);
}
