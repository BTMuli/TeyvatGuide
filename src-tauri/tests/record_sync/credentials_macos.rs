//! macOS native Keychain platform helpers 的纯函数回归检查。
//!
//! 真实钥匙串 CRUD 与系统授权由上层凭据生命周期检查覆盖；这里不改变用户搜索列表，
//! 也不启动 GUI 或修改系统钥匙串。
//! @since Beta v0.14.2

use super::*;
use core_foundation::{
  array::CFArray, base::TCFType, data::CFData, dictionary::CFMutableDictionary,
};
use zeroize::Zeroizing;

/// 仅使用原生 service 命名空间，避免读取上一轮试验条目。
/// @since Beta v0.14.2
#[test]
fn native_service_isolated_from_previous_namespace() {
  let service = scoped_service("TeyvatGuide").unwrap();
  assert_eq!(service, "TeyvatGuide.record-sync-webdav.native");
  assert_ne!(service, "TeyvatGuide.record-sync-webdav");
  assert_eq!(KEYCHAIN_ACCOUNT, "webdav");
}

/// 拒绝不适合进入 CFString 的 service 输入，并限制拼接后的长度。
/// @since Beta v0.14.2
#[test]
fn service_scope_rejects_invalid_identifiers() {
  assert!(matches!(scoped_service(""), Err(StorageError::Failed)));
  assert!(matches!(scoped_service("bad\0service"), Err(StorageError::Failed)));
  assert!(matches!(scoped_service(&"x".repeat(MAX_SERVICE_BYTES)), Err(StorageError::Failed)));
}

/// 唯一项查询允许单一字典或单元素数组，重复项在读取身份和密码前即被拒绝。
/// @since Beta v0.14.2
#[test]
fn metadata_requires_one_dictionary() {
  let dictionary = CFMutableDictionary::<CFString, CFType>::new().to_immutable();
  assert!(single_dictionary(&dictionary.as_CFType()).is_ok());
  let one = CFArray::from_CFTypes(std::slice::from_ref(&dictionary));
  assert!(single_dictionary(&one.as_CFType()).is_ok());
  let duplicate = CFArray::from_CFTypes(&[dictionary.clone(), dictionary]);
  assert!(matches!(single_dictionary(&duplicate.as_CFType()), Err(StorageError::Failed)));
}

/// 将测试输入放入属性字典，复用生产路径的 CFData 长度和 UTF-8 校验。
/// @since Beta v0.14.2
fn password_from_bytes(bytes: &[u8]) -> StorageResult<Zeroizing<String>> {
  let key = cf_key(unsafe { kSecValueData });
  let data = CFData::from_buffer(bytes);
  let mut dictionary = CFMutableDictionary::new();
  dictionary.add(&key, &data.as_CFType());
  let dictionary = dictionary.to_immutable();
  password_attribute(&dictionary)
}

/// 读取合法 UTF-8 密码后仍返回 Zeroizing 字符串。
/// @since Beta v0.14.2
#[test]
fn password_attribute_accepts_bounded_utf8() {
  let password = password_from_bytes("密码🔒".as_bytes()).unwrap();
  assert_eq!(password.as_str(), "密码🔒");
}

/// 读取密码前拒绝空值、超出上限或非 UTF-8 的 CFData。
/// @since Beta v0.14.2
#[test]
fn password_attribute_rejects_invalid_data() {
  assert!(matches!(password_from_bytes(&[]), Err(StorageError::Failed)));

  let too_long = vec![b'p'; super::MAX_PASSWORD_BYTES + 1];
  assert!(matches!(password_from_bytes(&too_long), Err(StorageError::Failed)));

  assert!(matches!(password_from_bytes(&[0xff]), Err(StorageError::Failed)));
}
