//! Windows Credential Manager metadata boundary tests; no real system credentials are touched.
//! @since Beta v0.14.2

use super::*;
use windows_sys::Win32::{
  Foundation::{ERROR_NO_SUCH_LOGON_SESSION, ERROR_NOT_FOUND},
  Security::Credentials::{CREDENTIAL_ATTRIBUTEW, CREDENTIALW},
};

/// 合成的最小 WebDAV 身份，不访问系统凭据库。
/// @since Beta v0.14.2
fn identity() -> CredentialIdentity {
  CredentialIdentity::new("https://example.test/dav/".into(), "test-user".into(), false).unwrap()
}

/// 跨越多个属性分片的合成身份。
/// @since Beta v0.14.2
fn multi_identity() -> CredentialIdentity {
  let address = format!("https://example.test/{}", "a".repeat(270));
  CredentialIdentity::new(address, "test-user".into(), false).unwrap()
}

/// 仅为纯内存边界测试构造 API 指针视图。
/// @since Beta v0.14.2
fn raw_attributes(attributes: &mut [AttributeStorage]) -> Vec<CREDENTIAL_ATTRIBUTEW> {
  attributes.iter_mut().map(AttributeStorage::raw).collect()
}

/// 身份属性可按任意系统返回顺序重组。
/// @since Beta v0.14.2
#[test]
fn identity_attributes_roundtrip_without_relying_on_os_order() {
  let expected = multi_identity();
  let mut attributes = identity_attributes("TeyvatGuide", &expected).unwrap();
  let mut raw = raw_attributes(&mut attributes);
  raw.reverse();
  assert_eq!(decode_attributes(raw.as_ptr(), raw.len() as u32).unwrap(), expected);
}

/// 拒绝缺失、重复或超过原生属性容量的身份分片。
/// @since Beta v0.14.2
#[test]
fn identity_attributes_reject_missing_duplicate_and_oversized_chunks() {
  let mut missing = identity_attributes("TeyvatGuide", &multi_identity()).unwrap();
  missing.pop();
  let raw = raw_attributes(&mut missing);
  assert!(decode_attributes(raw.as_ptr(), raw.len() as u32).is_err());

  let mut duplicate = identity_attributes("TeyvatGuide", &identity()).unwrap();
  let mut raw = raw_attributes(&mut duplicate);
  let first = CREDENTIAL_ATTRIBUTEW {
    Keyword: raw[0].Keyword,
    Flags: raw[0].Flags,
    ValueSize: raw[0].ValueSize,
    Value: raw[0].Value,
  };
  raw.push(first);
  assert!(decode_attributes(raw.as_ptr(), raw.len() as u32).is_err());

  let mut oversized = identity_attributes("TeyvatGuide", &identity()).unwrap();
  let mut raw = raw_attributes(&mut oversized);
  raw[0].ValueSize = (CHUNK_BYTES + 1) as u32;
  assert!(decode_attributes(raw.as_ptr(), raw.len() as u32).is_err());
}

/// 完整保留目录和用户名上限所需的 21 个属性分片。
/// @since Beta v0.14.2
#[test]
fn identity_attributes_keep_the_full_21_chunk_capacity() {
  let prefix = "https://example.test/";
  let address = format!("{prefix}{}", "a".repeat(MAX_ADDRESS_BYTES - prefix.len()));
  let largest = CredentialIdentity::new(address, "u".repeat(MAX_USERNAME_BYTES), false).unwrap();
  let mut attributes = identity_attributes("TeyvatGuide", &largest).unwrap();
  assert_eq!(attributes.len(), MAX_ATTRIBUTE_COUNT);
  let mut raw = raw_attributes(&mut attributes);
  raw.reverse();
  assert_eq!(decode_attributes(raw.as_ptr(), raw.len() as u32).unwrap(), largest);
}

/// 区分条目不存在与当前登录会话不提供凭据库。
/// @since Beta v0.14.2
#[test]
fn credential_errors_distinguish_exact_not_found_from_unavailable_session() {
  assert!(matches!(classify_credential_error(ERROR_NOT_FOUND), StorageError::Missing));
  assert!(matches!(
    classify_credential_error(ERROR_NO_SUCH_LOGON_SESSION),
    StorageError::Unavailable
  ));
}

/// 仅接受有效 UTF-8 且不超过 2560 字节的密码 blob。
/// @since Beta v0.14.2
#[test]
fn password_blob_requires_utf8_and_respects_2560_byte_cap() {
  let mut valid = "密".repeat(853);
  valid.push('a');
  assert_eq!(valid.len(), MAX_PASSWORD_BYTES);
  let mut bytes = valid.as_bytes().to_vec();
  let credential = CREDENTIALW {
    CredentialBlobSize: bytes.len() as u32,
    CredentialBlob: bytes.as_mut_ptr(),
    ..Default::default()
  };
  assert_eq!(password_from_credential(&credential).unwrap().as_str(), valid);

  let oversized = vec![b'a'; MAX_PASSWORD_BYTES + 1];
  let credential = CREDENTIALW {
    CredentialBlobSize: oversized.len() as u32,
    CredentialBlob: oversized.as_ptr() as *mut u8,
    ..Default::default()
  };
  assert!(password_from_credential(&credential).is_err());

  let mut invalid = vec![0xff];
  let credential = CREDENTIALW {
    CredentialBlobSize: invalid.len() as u32,
    CredentialBlob: invalid.as_mut_ptr(),
    ..Default::default()
  };
  assert!(password_from_credential(&credential).is_err());
}
