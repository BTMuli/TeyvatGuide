//! 系统密码库边界回归及显式运行的真实用户会话验收。
//! @since Beta v0.14.2

use super::*;

/// 身份编码保持完整长度，拒绝损坏格式而不猜测账号。
/// @since Beta v0.14.2
#[test]
fn identity_metadata_roundtrips_full_limits_and_rejects_malformed_values() {
  let prefix = "https://example.test/";
  let address = format!("{prefix}{}", "a".repeat(4096 - prefix.len()));
  let identity = CredentialIdentity::new(address, "账".repeat(341) + "a", false).unwrap();
  let bytes = encode_identity(&identity);
  assert_eq!(bytes.len(), MAX_IDENTITY_BYTES);
  assert_eq!(decode_identity(&bytes).unwrap(), identity);
  for invalid in [
    b"missing-separator".as_slice(),
    b"\xff\0test",
    b"https://example.test/\0a\0b",
    b"https://user:secret@example.test/\0test",
  ] {
    assert!(decode_identity(invalid).is_err());
  }
  assert!(decode_identity(&vec![0; MAX_IDENTITY_BYTES + 1]).is_err());
}

/// 目录授权比较实际请求的路径段，原始地址与账号仍是唯一对外字段。
/// @since Beta v0.14.2
#[test]
fn credential_scope_matches_serialized_segments_and_account() {
  let root = CredentialIdentity::new(
    String::from("https://EXAMPLE.test:443/dav/目录/"),
    String::from("user"),
    false,
  )
  .unwrap();
  assert_eq!(
    serde_json::to_value(&root).unwrap(),
    serde_json::json!({"address": "https://EXAMPLE.test:443/dav/目录/", "username": "user"})
  );
  for address in [
    "https://example.test/dav/目录",
    "https://example.test/dav/%E7%9B%AE%E5%BD%95/nested/",
    "https://example.test/dav/目录/one/two",
  ] {
    assert!(root.permits(&CredentialTarget::new(address, "user", false).unwrap()), "{address}");
  }
  for address in [
    "https://example.test/dav/",
    "https://example.test/dav/目录2/",
    "https://example.test/%64av/目录/",
    "https://example.test/dav/目录//nested",
    "https://example.test:444/dav/目录",
    "https://other.test/dav/目录",
    "http://example.test/dav/目录",
  ] {
    assert!(!root.permits(&CredentialTarget::new(address, "user", true).unwrap()), "{address}");
  }
  assert!(!root.permits(&CredentialTarget::new(&root.address, "other", false).unwrap()));
}

/// 原始根目录可授权子目录，空段和反斜杠的旧地址只能原样匹配。
/// @since Beta v0.14.2
#[test]
fn credential_scope_preserves_raw_path_boundaries() {
  let child = CredentialTarget::new("https://example.test/dav/child", "user", false).unwrap();
  for address in ["https://example.test", "https://example.test/"] {
    assert!(CredentialTarget::new(address, "user", false).unwrap().permits(&child));
  }
  for address in ["https://example.test/dav//", r"https://example.test\dav"] {
    let root = CredentialTarget::new(address, "user", false).unwrap();
    assert!(root.permits(&root));
    assert!(!root.permits(&child));
    assert!(!CredentialTarget::new("https://example.test/", "user", false).unwrap().permits(&root));
  }
  let ambiguous = CredentialTarget::new("https:///example.test", "user", false).unwrap();
  assert!(!ambiguous.permits(&child));
  for segment in ["..", "%2e", "%2F", "%5C", "%252F", "%", "%zz", "%3B", "%01", "%ff"] {
    let address = format!("https://example.test/dav/{segment}/");
    assert!(CredentialTarget::new(&address, "user", false).is_err(), "{address}");
  }
}

/// 身份不符时跳过系统授权，授权失败和没有匹配项保留不同的错误语义。
/// @since Beta v0.14.2
#[test]
fn unlock_only_reads_password_after_matching_the_target() {
  let saved: CredentialIdentity =
    CredentialIdentity::new("https://example.test/dav/".into(), "user".into(), false).unwrap();
  let other = CredentialTarget::new("https://example.test/dav/", "other", false).unwrap();
  let missed = saved.clone().unlock(&other, |_| panic!("unexpected password access"));
  assert!(matches!(missed, Ok(None)));
  let target = CredentialTarget::new("https://example.test/dav/child", "user", false).unwrap();
  let denied = saved.clone().unlock(&target, |_| Err(StorageError::Failed));
  assert!(matches!(denied, Err(StorageError::Failed)));
  let unlocked = saved
    .clone()
    .unlock(&target, |identity| {
      assert_eq!(identity, &saved);
      Ok(Zeroizing::new("synthetic".to_owned()))
    })
    .unwrap()
    .unwrap();
  assert_eq!(unlocked.identity, saved);
  assert_eq!(unlocked.password.as_str(), "synthetic");
}

/// 协议确认与平台保存限额在系统调用前拒绝；手输仍保持 4096 字节。
/// @since Beta v0.14.2
#[test]
fn system_password_preflight_preserves_http_consent_and_manual_limits() {
  let service = "unused-invalid-input-scope";
  let address = "http://example.test/dav/";
  assert!(
    save(service, address.into(), "test".into(), "test-password", false)
      .unwrap_err()
      .starts_with("WEBDAV_HTTP_INSECURE")
  );
  assert!(load(service, address, "test", false).unwrap_err().starts_with("WEBDAV_HTTP_INSECURE"));
  assert_eq!(save(service, address.into(), "test".into(), "", true), Err(MISSING));
  assert!(
    save(
      service,
      address.into(),
      "test".into(),
      &"a".repeat(platform::MAX_PASSWORD_BYTES + 1),
      true,
    )
    .is_err()
  );
  assert!(validate_password(&"a".repeat(4096)).is_ok());
  assert!(validate_password(&"a".repeat(4097)).is_err());
}

/// 真实会话中只操作随机本应用作用域，不接触现有用户密码。
/// @since Beta v0.14.2
#[cfg(any(target_os = "macos", target_os = "windows"))]
#[test]
#[ignore = "requires an unlocked interactive user session with a persistent OS credential store"]
fn system_vault_password_lifecycle() {
  /// 异常退出仍精确清理本次随机条目。
  /// @since Beta v0.14.2
  struct Cleanup(String);
  impl Drop for Cleanup {
    /// 尽力清理本用例的条目，不删除其他凭据。
    /// @since Beta v0.14.2
    fn drop(&mut self) {
      let _ = forget(&self.0);
    }
  }
  let service = format!("TeyvatGuide.RecordSync.NativeValidation.{}", uuid::Uuid::new_v4());
  let _cleanup = Cleanup(service.clone());
  eprintln!("NATIVE_VAULT_E2E_NAMESPACE={service}");
  assert!(
    platform::is_available(),
    "persistent system credential storage must be available; do not skip this acceptance"
  );
  assert!(platform::metadata(&service).unwrap().is_none());
  let address = "https://example.test/dav/";
  let username = "synthetic-user";
  let password =
    "密".repeat(platform::MAX_PASSWORD_BYTES / 3) + &"a".repeat(platform::MAX_PASSWORD_BYTES % 3);
  save(&service, address.into(), username.into(), &password, false).unwrap();
  let info = status(&service);
  assert!(info.available && info.has_saved);
  assert_eq!(info.max_password_bytes, platform::MAX_PASSWORD_BYTES);
  assert_eq!(info.saved.unwrap().username, username);
  assert_eq!(load(&service, address, username, false).unwrap(), password);
  let serialized = serde_json::to_string(&status(&service)).unwrap();
  assert!(!serialized.contains(&password));
  assert_eq!(load(&service, address, "other", false), Err(MISSING));
  assert_eq!(load(&service, "https://example.test/other/", username, false), Err(MISSING));
  assert!(
    load(&service, "http://example.test/dav/", username, false)
      .unwrap_err()
      .starts_with("WEBDAV_HTTP_INSECURE")
  );
  // 不合法替换不访问系统库，也不会破坏此前保存值。
  let too_long = "a".repeat(platform::MAX_PASSWORD_BYTES + 1);
  assert!(save(&service, address.into(), username.into(), &too_long, false).is_err());
  assert_eq!(load(&service, address, username, false).unwrap(), password);
  save(&service, address.into(), username.into(), "replacement-password", false).unwrap();
  assert_eq!(load(&service, address, username, false).unwrap(), "replacement-password");
  // 同一原生写入同时更新完整身份和密码，不留下独立 metadata 项。
  let prefix = "https://example.test/";
  let long_address = format!("{prefix}{}", "a".repeat(4096 - prefix.len()));
  let long_username = "u".repeat(1024);
  save(&service, long_address.clone(), long_username.clone(), "synthetic", false).unwrap();
  assert_eq!(load(&service, &long_address, &long_username, false).unwrap(), "synthetic");
  assert_eq!(load(&service, address, username, false), Err(MISSING));
  assert!(platform::metadata(&format!("{service}.other")).unwrap().is_none());
  forget(&service).unwrap();
  assert!(platform::metadata(&service).unwrap().is_none());
  assert!(!status(&service).has_saved);
  assert_eq!(load(&service, &long_address, &long_username, false), Err(MISSING));
  forget(&service).unwrap();
  eprintln!("NATIVE_VAULT_E2E_CLEANED={service}");
}
