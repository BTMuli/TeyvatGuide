//! WebDAV 密码由当前用户的系统凭据库管理，不接入应用备份或同步快照。
//! @since Beta v0.14.2

use super::webdav::{parse_directory, validate_password, validate_username};
use serde::Serialize;
use zeroize::Zeroizing;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod platform;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
  use super::{CredentialIdentity, StorageError, StorageResult, StoredCredential};
  pub(super) const MAX_PASSWORD_BYTES: usize = 0;
  /// 其他平台没有本机密码存储实现。
  /// @since Beta v0.14.2
  pub(super) fn is_available() -> bool {
    false
  }
  /// 不读取其他平台的凭据项。
  /// @since Beta v0.14.2
  pub(super) fn metadata(_: &str) -> StorageResult<Option<CredentialIdentity>> {
    Err(StorageError::Unavailable)
  }
  /// 不读取其他平台的密码。
  /// @since Beta v0.14.2
  pub(super) fn read(_: &str) -> StorageResult<Option<StoredCredential>> {
    Err(StorageError::Unavailable)
  }
  /// 不把密码写入替代文件。
  /// @since Beta v0.14.2
  pub(super) fn replace(_: &str, _: &StoredCredential) -> StorageResult<()> {
    Err(StorageError::Unavailable)
  }
  /// 其他平台没有本机凭据项。
  /// @since Beta v0.14.2
  pub(super) fn remove(_: &str) -> StorageResult<()> {
    Err(StorageError::Unavailable)
  }
}

const MAX_IDENTITY_BYTES: usize = 4096 + 1 + 1024;
const MISSING: &str = "WEBDAV_CREDENTIAL_MISSING：没有此目录和账号的本机密码，请手动输入";
const READ_FAILED: &str = "WEBDAV_CREDENTIAL_READ：无法读取系统保存的密码，请授权访问或手动输入";
const SAVE_FAILED: &str = "WEBDAV_CREDENTIAL_SAVE：未能保存密码，请手动输入或稍后重试";
const TOO_LONG: &str = "WEBDAV_CREDENTIAL_LENGTH：密码超过本机系统凭据库的保存上限，可继续手动同步";
const FORGET_FAILED: &str = "WEBDAV_CREDENTIAL_FORGET：无法删除系统保存的密码，请授权访问后重试";
pub(crate) const STORAGE_UNAVAILABLE: &str =
  "WEBDAV_CREDENTIAL_STORAGE：系统凭据库不可用于本机持久保存，请手动输入密码";

/// 原生错误只保留分类，不泄露密码或系统诊断正文。
/// @since Beta v0.14.2
#[derive(Debug)]
enum StorageError {
  Unavailable,
  Missing,
  Failed,
}

type StorageResult<T> = Result<T, StorageError>;
type CredentialResult<T> = Result<T, &'static str>;

/// 对外只提供有助于恢复操作的固定错误信息。
/// @since Beta v0.14.2
fn storage_failure(error: StorageError, fallback: &'static str) -> &'static str {
  match error {
    StorageError::Unavailable => STORAGE_UNAVAILABLE,
    _ => fallback,
  }
}

/// 同一系统凭据项中的非秘密身份；匹配完整原始目录和用户名。
/// @since Beta v0.14.2
#[derive(Debug, PartialEq, Eq, Serialize)]
struct CredentialIdentity {
  address: String,
  username: String,
}

/// 系统读取的密码仅由 Rust 请求使用，退出作用域时清零 Rust 持有的副本。
/// @since Beta v0.14.2
struct StoredCredential {
  identity: CredentialIdentity,
  password: Zeroizing<String>,
}

/// 状态响应只含可用性、平台容量和身份，不向 WebView 返回密码。
/// @since Beta v0.14.2
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CredentialStatus {
  available: bool,
  max_password_bytes: usize,
  has_saved: bool,
  saved: Option<CredentialIdentity>,
}

/// 保存、读取与网络请求共用相同地址和用户名规则。
/// @since Beta v0.14.2
fn validate_identity(address: &str, username: &str, unsafe_http: bool) -> CredentialResult<()> {
  parse_directory(address, unsafe_http)?;
  validate_username(username)?;
  Ok(())
}

/// 输入禁止 NUL，故一个分隔符即可无损保存身份，无需自定义密码信封。
/// @since Beta v0.14.2
fn encode_identity(identity: &CredentialIdentity) -> Vec<u8> {
  let mut bytes = Vec::with_capacity(identity.address.len() + 1 + identity.username.len());
  bytes.extend_from_slice(identity.address.as_bytes());
  bytes.push(0);
  bytes.extend_from_slice(identity.username.as_bytes());
  bytes
}

/// 校验来自系统凭据库的身份元数据，保留原输入长度范围。
/// @since Beta v0.14.2
fn decode_identity(bytes: &[u8]) -> StorageResult<CredentialIdentity> {
  if bytes.len() > MAX_IDENTITY_BYTES {
    return Err(StorageError::Failed);
  }
  let text = std::str::from_utf8(bytes).map_err(|_| StorageError::Failed)?;
  let (address, username) = text.split_once('\0').ok_or(StorageError::Failed)?;
  validate_identity(address, username, true).map_err(|_| StorageError::Failed)?;
  Ok(CredentialIdentity { address: address.to_owned(), username: username.to_owned() })
}

/// 只查元数据；不可读的旧项仍保留忘记入口，不为状态读取密码。
/// @since Beta v0.14.2
pub(crate) fn status(service: &str) -> CredentialStatus {
  let (has_saved, saved) = match platform::metadata(service) {
    Ok(Some(identity)) => (true, Some(identity)),
    Ok(None) => (false, None),
    Err(_) => (true, None),
  };
  CredentialStatus {
    available: platform::is_available(),
    max_password_bytes: platform::MAX_PASSWORD_BYTES,
    has_saved,
    saved,
  }
}

/// 显式保存时一次写入身份和密码，由系统负责保护与持久化。
/// @since Beta v0.14.2
pub(crate) fn save(
  service: &str,
  address: String,
  username: String,
  password: &str,
  unsafe_http: bool,
) -> CredentialResult<()> {
  validate_identity(&address, &username, unsafe_http)?;
  validate_password(password)?;
  if password.is_empty() {
    return Err(MISSING);
  }
  if password.len() > platform::MAX_PASSWORD_BYTES {
    return Err(TOO_LONG);
  }
  let saved = StoredCredential {
    identity: CredentialIdentity { address, username },
    password: Zeroizing::new(password.to_owned()),
  };
  platform::replace(service, &saved).map_err(|error| storage_failure(error, SAVE_FAILED))
}

/// 匹配完整身份后才读取密码；系统授权期间条目变化时再次拒绝不匹配结果。
/// @since Beta v0.14.2
pub(crate) fn load(
  service: &str,
  address: &str,
  username: &str,
  unsafe_http: bool,
) -> CredentialResult<String> {
  validate_identity(address, username, unsafe_http)?;
  let identity = platform::metadata(service)
    .map_err(|error| storage_failure(error, READ_FAILED))?
    .ok_or(MISSING)?;
  if identity.address != address || identity.username != username {
    return Err(MISSING);
  }
  let saved =
    platform::read(service).map_err(|error| storage_failure(error, READ_FAILED))?.ok_or(MISSING)?;
  if saved.identity != identity {
    return Err(MISSING);
  }
  if saved.password.is_empty()
    || saved.password.len() > platform::MAX_PASSWORD_BYTES
    || validate_password(&saved.password).is_err()
  {
    return Err(READ_FAILED);
  }
  Ok(saved.password.to_string())
}

/// 仅删除当前用户的本应用条目，不修改服务器密码或其他系统凭据。
/// @since Beta v0.14.2
pub(crate) fn forget(service: &str) -> CredentialResult<()> {
  platform::remove(service).map_err(|error| storage_failure(error, FORGET_FAILED))
}

#[cfg(test)]
#[path = "../../../tests/record_sync/credentials.rs"]
mod tests;
