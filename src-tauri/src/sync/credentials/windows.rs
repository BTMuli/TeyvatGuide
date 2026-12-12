//! Windows Generic Credential Manager WebDAV password storage.
//! @since Beta v0.14.2

use super::{
  CredentialIdentity, StorageError, StorageResult, StoredCredential, decode_identity,
  encode_identity,
};
use std::{ffi::c_void, ptr, slice};
use windows_sys::Win32::{
  Foundation::{ERROR_NO_SUCH_LOGON_SESSION, ERROR_NOT_FOUND, GetLastError},
  Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CRED_TYPE_MAXIMUM, CREDENTIAL_ATTRIBUTEW,
    CREDENTIALW, CredDeleteW, CredFree, CredGetSessionTypes, CredReadW, CredWriteW,
  },
};
use zeroize::{Zeroize, Zeroizing};

pub(super) const MAX_PASSWORD_BYTES: usize = 2560;
const CHUNK_BYTES: usize = 256;
const MAX_ADDRESS_BYTES: usize = 4096;
const MAX_USERNAME_BYTES: usize = 1024;
const MAX_IDENTITY_BYTES: usize = MAX_ADDRESS_BYTES + 1 + MAX_USERNAME_BYTES;
const MAX_ATTRIBUTE_COUNT: usize = MAX_IDENTITY_BYTES.div_ceil(CHUNK_BYTES);
const MAX_SERVICE_CHARS: usize = 256;
const TARGET_SUFFIX: &str = ".RecordSync.WebDavPassword.Native";
const ATTRIBUTE_PREFIX: &str = "RecordSync.Identity.v1.";

/// 只允许来自可信应用配置的有限服务标识。
/// @since Beta v0.14.2
fn validate_service(service: &str) -> StorageResult<()> {
  if service.is_empty()
    || service.chars().count() > MAX_SERVICE_CHARS
    || service.chars().any(|character| character == '\0')
  {
    return Err(StorageError::Failed);
  }
  Ok(())
}

/// 生成与旧 hybrid 项隔离的原生 Credential Manager 目标名。
/// @since Beta v0.14.2
fn target_name(service: &str) -> StorageResult<Vec<u16>> {
  validate_service(service)?;
  let name = format!("{service}{TARGET_SUFFIX}");
  let mut wide: Vec<u16> = name.encode_utf16().collect();
  if wide.len() > 32_767 {
    return Err(StorageError::Failed);
  }
  wide.push(0);
  Ok(wide)
}

/// Generic Credential 的错误只保留可行动分类，不携带系统正文。
/// @since Beta v0.14.2
fn classify_credential_error(status: u32) -> StorageError {
  match status {
    ERROR_NO_SUCH_LOGON_SESSION => StorageError::Unavailable,
    ERROR_NOT_FOUND => StorageError::Missing,
    _ => StorageError::Failed,
  }
}

/// 读取最近一次 Windows API 错误。
/// @since Beta v0.14.2
fn credential_error() -> StorageError {
  classify_credential_error(unsafe { GetLastError() })
}

/// 仅在系统允许 Generic Credential 持久到本机时报告可用。
/// @since Beta v0.14.2
pub(super) fn is_available() -> bool {
  let mut persistence = [0u32; CRED_TYPE_MAXIMUM as usize];
  unsafe {
    CredGetSessionTypes(CRED_TYPE_MAXIMUM, persistence.as_mut_ptr()) != 0
      && persistence[CRED_TYPE_GENERIC as usize] >= CRED_PERSIST_LOCAL_MACHINE
  }
}

/// Credential Manager 返回块的独占释放 guard。
/// @since Beta v0.14.2
struct CredentialGuard(*mut CREDENTIALW);

impl Drop for CredentialGuard {
  /// 只释放本次 CredReadW 返回的内存。
  /// @since Beta v0.14.2
  fn drop(&mut self) {
    // SAFETY: pointer 只来自成功的 CredReadW；Blob 是系统返回块内可写、有界的数据。
    unsafe {
      let credential = &mut *self.0;
      let length = credential.CredentialBlobSize as usize;
      if (1..=MAX_PASSWORD_BYTES).contains(&length) && !credential.CredentialBlob.is_null() {
        slice::from_raw_parts_mut(credential.CredentialBlob, length).zeroize();
      }
      CredFree(self.0.cast::<c_void>());
    }
  }
}

/// 读取单个 Generic Credential，并在 guard 作用域内执行有限解析。
/// @since Beta v0.14.2
fn with_credential<T>(
  service: &str,
  callback: impl FnOnce(&CREDENTIALW) -> StorageResult<T>,
) -> StorageResult<Option<T>> {
  let target = target_name(service)?;
  let mut credential = ptr::null_mut();
  // SAFETY: target 是本函数拥有的 NUL 结尾宽字符串，输出槽有效。
  if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
    return match credential_error() {
      StorageError::Missing => Ok(None),
      error => Err(error),
    };
  }
  if credential.is_null() {
    return Err(StorageError::Failed);
  }
  let guard = CredentialGuard(credential);
  // SAFETY: guard 保证 CredentialW 在 callback 返回前有效。
  callback(unsafe { &*guard.0 }).map(Some)
}

/// 生成固定编号的完整身份属性，不借用 Generic UserName 字段。
/// @since Beta v0.14.2
fn attribute_keyword(index: usize) -> StorageResult<Vec<u16>> {
  let name = format!("{ATTRIBUTE_PREFIX}{index:02}");
  let mut wide: Vec<u16> = name.encode_utf16().collect();
  if wide.len() > 256 {
    return Err(StorageError::Failed);
  }
  wide.push(0);
  Ok(wide)
}

/// Credential Manager 属性的拥有缓冲区；指针只在一次 API 调用期间有效。
/// @since Beta v0.14.2
struct AttributeStorage {
  keyword: Vec<u16>,
  value: Vec<u8>,
}

impl AttributeStorage {
  /// 构造 windows-sys 所需的属性指针视图。
  /// @since Beta v0.14.2
  fn raw(&mut self) -> CREDENTIAL_ATTRIBUTEW {
    CREDENTIAL_ATTRIBUTEW {
      Keyword: self.keyword.as_mut_ptr(),
      Flags: 0,
      ValueSize: self.value.len() as u32,
      Value: self.value.as_mut_ptr(),
    }
  }
}

/// 将完整身份原样分片到同一 Generic Credential 的属性中。
/// @since Beta v0.14.2
fn identity_attributes(
  service: &str,
  identity: &CredentialIdentity,
) -> StorageResult<Vec<AttributeStorage>> {
  validate_service(service)?;
  let metadata = encode_identity(identity);
  if identity.address.len() > MAX_ADDRESS_BYTES
    || identity.username.len() > MAX_USERNAME_BYTES
    || metadata.is_empty()
    || metadata.len() > MAX_IDENTITY_BYTES
  {
    return Err(StorageError::Failed);
  }
  let count = metadata.len().div_ceil(CHUNK_BYTES);
  if !(1..=MAX_ATTRIBUTE_COUNT).contains(&count) {
    return Err(StorageError::Failed);
  }
  let mut attributes = Vec::with_capacity(count);
  for (index, chunk) in metadata.chunks(CHUNK_BYTES).enumerate() {
    attributes.push(AttributeStorage { keyword: attribute_keyword(index)?, value: chunk.to_vec() });
  }
  Ok(attributes)
}

/// 读取系统返回的 NUL 结尾 UTF-16 属性名，并拒绝无界扫描。
/// @since Beta v0.14.2
fn utf16_string(pointer: *const u16) -> StorageResult<String> {
  if pointer.is_null() {
    return Err(StorageError::Failed);
  }
  for length in 0..=256 {
    // SAFETY: Credential Manager 返回有效的 NUL 结尾字符串；上限符合属性关键字限制。
    if unsafe { *pointer.add(length) } == 0 {
      // SAFETY: 前面的读取确认该范围内存在终止符。
      let units = unsafe { slice::from_raw_parts(pointer, length) };
      return String::from_utf16(units).map_err(|_| StorageError::Failed);
    }
  }
  Err(StorageError::Failed)
}

/// 从系统属性重排并校验完整身份。
/// @since Beta v0.14.2
fn decode_attributes(
  attributes: *const CREDENTIAL_ATTRIBUTEW,
  count: u32,
) -> StorageResult<CredentialIdentity> {
  let count = count as usize;
  if !(1..=MAX_ATTRIBUTE_COUNT).contains(&count) || attributes.is_null() {
    return Err(StorageError::Failed);
  }
  // SAFETY: 成功的 CredReadW 返回由 AttributeCount 描述的系统数组。
  let attributes = unsafe { slice::from_raw_parts(attributes, count) };
  let mut chunks: Vec<Option<Vec<u8>>> = (0..count).map(|_| None).collect();
  for attribute in attributes {
    let keyword = utf16_string(attribute.Keyword as *const u16)?;
    let Some(index_text) = keyword.strip_prefix(ATTRIBUTE_PREFIX) else {
      return Err(StorageError::Failed);
    };
    if index_text.len() != 2 || !index_text.bytes().all(|byte| byte.is_ascii_digit()) {
      return Err(StorageError::Failed);
    }
    let index = index_text.parse::<usize>().map_err(|_| StorageError::Failed)?;
    if index >= count || chunks[index].is_some() || attribute.Flags != 0 {
      return Err(StorageError::Failed);
    }
    let length = attribute.ValueSize as usize;
    if length == 0 || length > CHUNK_BYTES || attribute.Value.is_null() {
      return Err(StorageError::Failed);
    }
    if index + 1 < count && length != CHUNK_BYTES {
      return Err(StorageError::Failed);
    }
    // SAFETY: Value/ValueSize are bounded and non-null.
    chunks[index] = Some(unsafe { slice::from_raw_parts(attribute.Value, length) }.to_vec());
  }
  if chunks.iter().any(Option::is_none) {
    return Err(StorageError::Failed);
  }
  let metadata = chunks.into_iter().flatten().flatten().collect::<Vec<_>>();
  if metadata.len() > MAX_IDENTITY_BYTES {
    return Err(StorageError::Failed);
  }
  decode_identity(&metadata)
}

/// 只返回身份元数据，不复制或解析 CredentialBlob。
/// @since Beta v0.14.2
pub(super) fn metadata(service: &str) -> StorageResult<Option<CredentialIdentity>> {
  with_credential(service, |credential| {
    if credential.Type != CRED_TYPE_GENERIC {
      return Err(StorageError::Failed);
    }
    decode_attributes(credential.Attributes, credential.AttributeCount)
  })
}

/// 读取并立即验证有界 UTF-8 密码；Rust 副本退出作用域时清零。
/// @since Beta v0.14.2
fn password_from_credential(credential: &CREDENTIALW) -> StorageResult<Zeroizing<String>> {
  let length = credential.CredentialBlobSize as usize;
  if length == 0 || length > MAX_PASSWORD_BYTES || credential.CredentialBlob.is_null() {
    return Err(StorageError::Failed);
  }
  // SAFETY: length 已限制到 Credential Manager blob 上限，指针来自系统返回块。
  let bytes =
    Zeroizing::new(unsafe { slice::from_raw_parts(credential.CredentialBlob, length).to_vec() });
  let text = std::str::from_utf8(&bytes).map_err(|_| StorageError::Failed)?;
  if text.is_empty() {
    return Err(StorageError::Failed);
  }
  Ok(Zeroizing::new(text.to_owned()))
}

/// 读取完整身份和系统保存的 UTF-8 密码。
/// @since Beta v0.14.2
pub(super) fn read(service: &str) -> StorageResult<Option<StoredCredential>> {
  with_credential(service, |credential| {
    if credential.Type != CRED_TYPE_GENERIC {
      return Err(StorageError::Failed);
    }
    let identity = decode_attributes(credential.Attributes, credential.AttributeCount)?;
    let password = password_from_credential(credential)?;
    Ok(StoredCredential { identity, password })
  })
}

/// 单次 CredWriteW 原子替换，不先删除旧项，也不回退到 SESSION 持久性。
/// @since Beta v0.14.2
pub(super) fn replace(service: &str, saved: &StoredCredential) -> StorageResult<()> {
  if !is_available() {
    return Err(StorageError::Unavailable);
  }
  let mut target = target_name(service)?;
  let password = saved.password.as_bytes();
  if password.is_empty() || password.len() > MAX_PASSWORD_BYTES {
    return Err(StorageError::Failed);
  }
  let mut storage = identity_attributes(service, &saved.identity)?;
  let mut attributes = storage.iter_mut().map(AttributeStorage::raw).collect::<Vec<_>>();
  let mut credential = CREDENTIALW {
    Flags: 0,
    Type: CRED_TYPE_GENERIC,
    TargetName: target.as_mut_ptr(),
    Comment: ptr::null_mut(),
    LastWritten: Default::default(),
    CredentialBlobSize: password.len() as u32,
    CredentialBlob: password.as_ptr() as *mut u8,
    Persist: CRED_PERSIST_LOCAL_MACHINE,
    AttributeCount: attributes.len() as u32,
    Attributes: attributes.as_mut_ptr(),
    TargetAlias: ptr::null_mut(),
    UserName: ptr::null_mut(),
  };
  // SAFETY: pointers refer to owned buffers valid for this CredWriteW call.
  if unsafe { CredWriteW(&mut credential, 0) } == 0 {
    return Err(credential_error());
  }
  Ok(())
}

/// 删除当前用户的本应用项；系统报告不存在时幂等成功。
/// @since Beta v0.14.2
pub(super) fn remove(service: &str) -> StorageResult<()> {
  let target = target_name(service)?;
  // SAFETY: target 是本函数拥有的 NUL 结尾宽字符串。
  if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
    return Ok(());
  }
  match credential_error() {
    StorageError::Missing => Ok(()),
    error => Err(error),
  }
}

#[cfg(test)]
#[path = "../../../tests/record_sync/credentials_windows.rs"]
mod tests;
