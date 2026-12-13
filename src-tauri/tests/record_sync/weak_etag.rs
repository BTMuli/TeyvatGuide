//! 发布预检的弱 ETag 和唯一快照文件名回归。
//! @since Beta v0.14.2

use super::*;
use reqwest::header::{ETAG, HeaderMap, HeaderValue};

/// 弱 ETag 只有在单值且语法完整时才有资格触发发布预检复读。
///
/// @since Beta v0.14.2
#[test]
fn weak_etag_requires_one_valid_value() {
  let mut headers = HeaderMap::new();
  assert!(weak_etag(&headers).is_none());

  headers.insert(ETAG, HeaderValue::from_static("W/\"valid\""));
  assert!(weak_etag(&headers).is_some());

  headers.insert(ETAG, HeaderValue::from_static("W/\"unterminated"));
  assert!(weak_etag(&headers).is_none());
  headers.insert(ETAG, HeaderValue::from_static("W/valid"));
  assert!(weak_etag(&headers).is_none());
  headers.insert(ETAG, HeaderValue::from_static("w/\"lowercase\""));
  assert!(weak_etag(&headers).is_none());
  headers.insert(ETAG, HeaderValue::from_static("W/\"one\", W/\"two\""));
  assert!(weak_etag(&headers).is_none());

  headers.insert(ETAG, HeaderValue::from_static("W/\"first\""));
  headers.append(ETAG, HeaderValue::from_static("W/\"second\""));
  assert!(weak_etag(&headers).is_none());
}

/// 稳定弱 ETag 不得被误当作强 ETag，且唯一文件名只允许精确 UUIDv4 对象。
///
/// @since Beta v0.14.2
#[test]
fn weak_etag_never_becomes_strong_and_unique_names_are_narrow() {
  let mut headers = HeaderMap::new();
  headers.insert(ETAG, HeaderValue::from_static("W/\"stable\""));
  assert!(weak_etag(&headers).is_some());
  assert!(strong_etag(&headers).is_none());

  let id = "11111111-1111-4111-8111-111111111111";
  assert!(unique_filename_id(&format!("teyvatguide-sync-{id}.json")).is_some());
  assert!(unique_filename_id(&format!("teyvatguide-sync-{id}.manifest.json")).is_some());
  for filename in [
    "teyvatguide-sync-current.json",
    "teyvatguide-sync-probe-v3.json",
    "teyvatguide-sync-probe-11111111-1111-4111-8111-111111111111.json",
    "teyvatguide-sync-11111111-1111-4111-0111-111111111111.json",
    "teyvatguide-sync-11111111-1111-4111-8111-111111111111.txt",
    "foreign-11111111-1111-4111-8111-111111111111.json",
  ] {
    assert!(unique_filename_id(filename).is_none(), "{filename}");
  }
}
