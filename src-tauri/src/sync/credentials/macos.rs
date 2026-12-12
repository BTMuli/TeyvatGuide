//! macOS 当前用户 file-based Keychain 凭据库桥接。
//!
//! 密码由 macOS Keychain Services 加密和访问控制；本模块不创建或管理独立密钥。
//! @since Beta v0.14.2

use super::{CredentialIdentity, StorageError, StorageResult, StoredCredential};
use core_foundation::{
  array::{CFArrayGetCount, CFArrayGetTypeID, CFArrayGetValueAtIndex, CFArrayRef},
  base::{CFGetTypeID, CFType, TCFType},
  boolean::CFBoolean,
  data::CFData,
  dictionary::{CFDictionary, CFDictionaryGetTypeID, CFDictionaryRef, CFMutableDictionary},
  number::CFNumber,
  string::{CFString, CFStringRef},
};
use security_framework::os::macos::keychain::{SecKeychain, SecPreferencesDomain};
use security_framework_sys::{
  base::{errSecItemNotFound, errSecSuccess},
  item::{
    kSecAttrAccount, kSecAttrService, kSecClass, kSecClassGenericPassword, kSecMatchLimit,
    kSecMatchLimitAll, kSecMatchSearchList, kSecReturnAttributes, kSecReturnData, kSecUseKeychain,
    kSecValueData,
  },
  keychain_item::{SecItemAdd, SecItemCopyMatching, SecItemDelete, SecItemUpdate},
};
use std::ptr;
use zeroize::Zeroizing;

unsafe extern "C" {
  static kSecAttrGeneric: CFStringRef;
}

pub(super) const MAX_PASSWORD_BYTES: usize = 4096;
const MAX_SERVICE_BYTES: usize = 256;
const SERVICE_SUFFIX: &str = ".record-sync-webdav.native";
const KEYCHAIN_ACCOUNT: &str = "webdav";

/// 只探测当前用户的默认 file-based Keychain，不创建或读取凭据项。
/// @since Beta v0.14.2
pub(super) fn is_available() -> bool {
  SecKeychain::default_for_domain(SecPreferencesDomain::User).is_ok()
}

/// 将可信应用 identifier 限制在本模块的原生 service 命名空间。
///
/// 原试验实现使用不同的 account/service，因此新实现不会把旧条目当作 UTF-8 密码读取，
/// 也不会迁移或自动删除那些条目。
/// @since Beta v0.14.2
fn scoped_service(service: &str) -> StorageResult<String> {
  if service.is_empty() || service.contains('\0') || service.len() > MAX_SERVICE_BYTES {
    return Err(StorageError::Failed);
  }
  let scoped = format!("{service}{SERVICE_SUFFIX}");
  if scoped.len() > MAX_SERVICE_BYTES {
    return Err(StorageError::Failed);
  }
  Ok(scoped)
}

/// 取得当前用户默认 file-based Keychain。
/// @since Beta v0.14.2
fn default_keychain() -> StorageResult<SecKeychain> {
  SecKeychain::default_for_domain(SecPreferencesDomain::User).map_err(|_| StorageError::Unavailable)
}

/// 在当前用户 file-based Keychain 上执行一次原子 SecItem 操作。
/// @since Beta v0.14.2
fn with_keychain<T>(operation: impl FnOnce(&SecKeychain) -> StorageResult<T>) -> StorageResult<T> {
  let keychain = default_keychain()?;
  operation(&keychain)
}

/// 将一个 Core Foundation key 转成可复用的字符串对象。
/// @since Beta v0.14.2
fn cf_key(reference: CFStringRef) -> CFString {
  // SAFETY: Security.framework exports immortal CFString keys; the get-rule wrapper only retains
  // the object for this function's caller.
  unsafe { CFString::wrap_under_get_rule(reference) }
}

/// 构造 generic-password 的精确 service/account 查询基底。
///
/// Add 必须用 `kSecUseKeychain` 指定目标；查询、更新和删除必须用同一 keychain 的
/// `kSecMatchSearchList`，避免受到进程全局搜索列表变化影响。
/// @since Beta v0.14.2
fn item_query_base(
  keychain: &SecKeychain,
  service: &str,
  for_add: bool,
) -> CFMutableDictionary<CFString, CFType> {
  let mut query = CFMutableDictionary::new();
  let class_key = cf_key(unsafe { kSecClass });
  let class_value = cf_key(unsafe { kSecClassGenericPassword });
  let service_key = cf_key(unsafe { kSecAttrService });
  let service_value = CFString::new(service);
  let account_key = cf_key(unsafe { kSecAttrAccount });
  let account_value = CFString::new(KEYCHAIN_ACCOUNT);
  query.add(&class_key, &class_value.as_CFType());
  query.add(&service_key, &service_value.as_CFType());
  query.add(&account_key, &account_value.as_CFType());

  if for_add {
    let scope_key = cf_key(unsafe { kSecUseKeychain });
    let scope_value = keychain.as_CFType();
    query.add(&scope_key, &scope_value);
  } else {
    let scope_key = cf_key(unsafe { kSecMatchSearchList });
    let scope_value = core_foundation::array::CFArray::from_CFTypes(std::slice::from_ref(keychain));
    query.add(&scope_key, &scope_value.as_CFType());
  }
  query
}

/// 构造只返回公开属性的唯一性查询。
///
/// `kSecMatchLimitAll` 与 `kSecReturnData` 不组合使用；Data+All 在 macOS file-based
/// Keychain 的 SecItem shim 上不是合法的读取形态。此查询只用于 metadata/status 和
/// 更新前的重复项检查。
/// @since Beta v0.14.2
fn metadata_query(keychain: &SecKeychain, service: &str) -> CFDictionary<CFString, CFType> {
  let mut query = item_query_base(keychain, service, false);
  let limit_key = cf_key(unsafe { kSecMatchLimit });
  let limit_value = cf_key(unsafe { kSecMatchLimitAll });
  query.add(&limit_key, &limit_value.as_CFType());
  let attributes_key = cf_key(unsafe { kSecReturnAttributes });
  let attributes_value = CFBoolean::true_value();
  query.add(&attributes_key, &attributes_value.as_CFType());
  query.to_immutable()
}

/// 构造单项 data+attributes 查询。
/// @since Beta v0.14.2
fn data_query(keychain: &SecKeychain, service: &str) -> CFDictionary<CFString, CFType> {
  let mut query = item_query_base(keychain, service, false);
  let limit_key = cf_key(unsafe { kSecMatchLimit });
  let limit_value = CFNumber::from(1_i64);
  query.add(&limit_key, &limit_value.as_CFType());
  let attributes_key = cf_key(unsafe { kSecReturnAttributes });
  let attributes_value = CFBoolean::true_value();
  query.add(&attributes_key, &attributes_value.as_CFType());
  let data_key = cf_key(unsafe { kSecReturnData });
  query.add(&data_key, &attributes_value.as_CFType());
  query.to_immutable()
}

/// 构造新增项，密码直接作为 Keychain 的 `kSecValueData`。
/// @since Beta v0.14.2
fn item_add_query(
  keychain: &SecKeychain,
  service: &str,
  identity: &[u8],
  password: &[u8],
) -> CFDictionary<CFString, CFType> {
  let mut query = item_query_base(keychain, service, true);
  let generic_key = cf_key(unsafe { kSecAttrGeneric });
  let generic_value = CFData::from_buffer(identity);
  let data_key = cf_key(unsafe { kSecValueData });
  let data_value = CFData::from_buffer(password);
  query.add(&generic_key, &generic_value.as_CFType());
  query.add(&data_key, &data_value.as_CFType());
  query.to_immutable()
}

/// 构造更新值，一次 SecItemUpdate 同时替换身份元数据和密码。
/// @since Beta v0.14.2
fn item_update_values(identity: &[u8], password: &[u8]) -> CFDictionary<CFString, CFType> {
  let mut values = CFMutableDictionary::new();
  let generic_key = cf_key(unsafe { kSecAttrGeneric });
  let generic_value = CFData::from_buffer(identity);
  let data_key = cf_key(unsafe { kSecValueData });
  let data_value = CFData::from_buffer(password);
  values.add(&generic_key, &generic_value.as_CFType());
  values.add(&data_key, &data_value.as_CFType());
  values.to_immutable()
}

/// 调用 SecItemCopyMatching 并安全接管其 Create-rule 返回对象。
/// @since Beta v0.14.2
fn copy_matching(query: &CFDictionary<CFString, CFType>) -> StorageResult<CFType> {
  let mut result: core_foundation::base::CFTypeRef = ptr::null();
  let status = unsafe { SecItemCopyMatching(query.as_concrete_TypeRef(), &mut result) };
  if status == errSecItemNotFound {
    return Err(StorageError::Missing);
  }
  if status != errSecSuccess || result.is_null() {
    return Err(StorageError::Failed);
  }
  // SAFETY: SecItemCopyMatching returned success and transferred one Create-rule CFTypeRef.
  Ok(unsafe { CFType::wrap_under_create_rule(result) })
}

/// 返回 SecItem 结果中的匹配项数量；拒绝无关的原始 CF 类型。
/// @since Beta v0.14.2
fn matching_count(result: &CFType) -> StorageResult<usize> {
  let type_id = unsafe { CFGetTypeID(result.as_CFTypeRef()) };
  if type_id == unsafe { CFArrayGetTypeID() } {
    Ok(unsafe { CFArrayGetCount(result.as_CFTypeRef() as CFArrayRef) as usize })
  } else if type_id == unsafe { CFDictionaryGetTypeID() } {
    Ok(1)
  } else {
    Err(StorageError::Failed)
  }
}

/// 从 SecItem 结果中取出唯一属性字典，并在 raw CFType 转换前检查类型。
/// @since Beta v0.14.2
fn single_dictionary(result: &CFType) -> StorageResult<CFDictionary<CFString, CFType>> {
  let type_id = unsafe { CFGetTypeID(result.as_CFTypeRef()) };
  if type_id == unsafe { CFDictionaryGetTypeID() } {
    // SAFETY: type_id was checked against CFDictionary before the typed wrapper is created.
    return Ok(unsafe {
      CFDictionary::<CFString, CFType>::wrap_under_get_rule(result.as_CFTypeRef() as CFDictionaryRef)
    });
  }
  if type_id != unsafe { CFArrayGetTypeID() } {
    return Err(StorageError::Failed);
  }

  let array = result.as_CFTypeRef() as CFArrayRef;
  let count = unsafe { CFArrayGetCount(array) };
  if count != 1 {
    return Err(StorageError::Failed);
  }
  let first = unsafe { CFArrayGetValueAtIndex(array, 0) };
  if first.is_null() || unsafe { CFGetTypeID(first) } != unsafe { CFDictionaryGetTypeID() } {
    return Err(StorageError::Failed);
  }
  // SAFETY: the element type was checked immediately above; get-rule retains it for the wrapper.
  Ok(unsafe { CFDictionary::<CFString, CFType>::wrap_under_get_rule(first as CFDictionaryRef) })
}

/// 从属性字典中读取有界 CFData，并只在长度校验后复制到 Rust 内存。
/// @since Beta v0.14.2
fn data_attribute(
  dictionary: &CFDictionary<CFString, CFType>,
  key: CFStringRef,
  limit: usize,
) -> StorageResult<CFData> {
  let key = cf_key(key);
  let value = dictionary.find(&key).ok_or(StorageError::Failed)?;
  let data = value.downcast::<CFData>().ok_or(StorageError::Failed)?;
  if data.len() < 0 || data.len() as usize > limit {
    return Err(StorageError::Failed);
  }
  Ok(data)
}

/// 从唯一属性字典中解码 bounded identity metadata。
/// @since Beta v0.14.2
fn identity_attribute(
  dictionary: &CFDictionary<CFString, CFType>,
) -> StorageResult<CredentialIdentity> {
  let data = data_attribute(dictionary, unsafe { kSecAttrGeneric }, super::MAX_IDENTITY_BYTES)?;
  let mut bytes = Vec::with_capacity(data.len() as usize);
  bytes.extend_from_slice(data.bytes());
  super::decode_identity(&bytes)
}

/// 从唯一属性字典中复制并验证 bounded UTF-8 password。
/// @since Beta v0.14.2
fn password_attribute(
  dictionary: &CFDictionary<CFString, CFType>,
) -> StorageResult<Zeroizing<String>> {
  let data = data_attribute(dictionary, unsafe { kSecValueData }, MAX_PASSWORD_BYTES)?;
  let length = data.len() as usize;
  if length == 0 {
    return Err(StorageError::Failed);
  }
  let mut password_bytes = Zeroizing::new(Vec::with_capacity(length));
  password_bytes.extend_from_slice(data.bytes());
  let text = std::str::from_utf8(&password_bytes).map_err(|_| StorageError::Failed)?;
  let mut password = Zeroizing::new(String::with_capacity(length));
  password.push_str(text);
  Ok(password)
}

/// 读取 metadata 查询并确认当前 service/account 只有一项。
/// @since Beta v0.14.2
fn metadata_for_keychain(
  keychain: &SecKeychain,
  service: &str,
) -> StorageResult<Option<CredentialIdentity>> {
  let result = match copy_matching(&metadata_query(keychain, service)) {
    Ok(result) => result,
    Err(StorageError::Missing) => return Ok(None),
    Err(error) => return Err(error),
  };
  if matching_count(&result)? != 1 {
    return Err(StorageError::Failed);
  }
  let dictionary = single_dictionary(&result)?;
  identity_attribute(&dictionary).map(Some)
}

/// 只读取当前原生项的公开身份 metadata，不返回或解锁密码 data。
/// @since Beta v0.14.2
pub(super) fn metadata(service: &str) -> StorageResult<Option<CredentialIdentity>> {
  let service = scoped_service(service)?;
  with_keychain(|keychain| metadata_for_keychain(keychain, &service))
}

/// 读取唯一原生项：metadata 先确认唯一，再以 DataOne 读取密码。
/// @since Beta v0.14.2
pub(super) fn read(service: &str) -> StorageResult<Option<StoredCredential>> {
  let service = scoped_service(service)?;
  with_keychain(|keychain| {
    let metadata = match metadata_for_keychain(keychain, &service)? {
      Some(metadata) => metadata,
      None => return Ok(None),
    };
    let result = copy_matching(&data_query(keychain, &service))?;
    let dictionary = single_dictionary(&result)?;
    let data_identity = identity_attribute(&dictionary)?;
    if data_identity.address != metadata.address || data_identity.username != metadata.username {
      return Err(StorageError::Failed);
    }
    let password = password_attribute(&dictionary)?;
    Ok(Some(StoredCredential { identity: metadata, password }))
  })
}

/// 原子新增或更新当前 service/account 的身份 metadata 与 UTF-8 密码。
/// @since Beta v0.14.2
pub(super) fn replace(service: &str, stored: &StoredCredential) -> StorageResult<()> {
  let service = scoped_service(service)?;
  let identity = super::encode_identity(&stored.identity);
  if identity.is_empty() || identity.len() > super::MAX_IDENTITY_BYTES {
    return Err(StorageError::Failed);
  }
  let password = stored.password.as_bytes();
  if password.is_empty()
    || password.len() > MAX_PASSWORD_BYTES
    || std::str::from_utf8(password).is_err()
  {
    return Err(StorageError::Failed);
  }

  with_keychain(|keychain| {
    let count = match copy_matching(&metadata_query(keychain, &service)) {
      Ok(result) => matching_count(&result)?,
      Err(StorageError::Missing) => 0,
      Err(error) => return Err(error),
    };
    if count > 1 {
      return Err(StorageError::Failed);
    }

    if count == 1 {
      let query = item_query_base(keychain, &service, false).to_immutable();
      let values = item_update_values(&identity, password);
      let status =
        unsafe { SecItemUpdate(query.as_concrete_TypeRef(), values.as_concrete_TypeRef()) };
      if status == errSecSuccess {
        Ok(())
      } else if status == errSecItemNotFound {
        Err(StorageError::Missing)
      } else {
        Err(StorageError::Failed)
      }
    } else {
      let query = item_add_query(keychain, &service, &identity, password);
      let status = unsafe { SecItemAdd(query.as_concrete_TypeRef(), ptr::null_mut()) };
      if status == errSecSuccess { Ok(()) } else { Err(StorageError::Failed) }
    }
  })
}

/// 删除当前原生 service/account 项；不存在或系统已完成删除均视为成功。
/// @since Beta v0.14.2
pub(super) fn remove(service: &str) -> StorageResult<()> {
  let service = scoped_service(service)?;
  with_keychain(|keychain| {
    let query = item_query_base(keychain, &service, false).to_immutable();
    let status = unsafe { SecItemDelete(query.as_concrete_TypeRef()) };
    if status == errSecSuccess || status == errSecItemNotFound {
      Ok(())
    } else {
      Err(StorageError::Failed)
    }
  })
}

#[cfg(test)]
#[path = "../../../tests/record_sync/credentials_macos.rs"]
mod tests;
