//! 本机凭据前置边界单元回归；通过 cfg(test) 挂载于 sync::credentials::tests。
//! @since Beta v0.14.2

use super::*;

#[test]
fn sync_http_credential_envelope_can_be_read() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("credential.json");
  let address = "http://example.test/dav/";
  write_file(
    &path,
    &CredentialFile {
      version: FORMAT_V1,
      identity: CredentialIdentity { address: address.into(), username: "test".into() },
      sealed: "00".into(),
    },
  )
  .unwrap();
  assert_eq!(read_file(&path).unwrap().unwrap().identity.address, address);
  assert!(load(&path, address, "test", false).unwrap_err().starts_with("WEBDAV_HTTP_INSECURE"));
  assert_eq!(load(&path, "https://example.test/dav/", "test", false), Err(MISSING));
  assert_eq!(load(&path, "http://example.test/other/", "test", true), Err(MISSING));
  assert_eq!(load(&path, address, "other", true), Err(MISSING));
}

#[test]
fn sync_http_credential_save_requires_consent_before_accessing_hardware() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("credential.json");
  let address = "http://example.test/dav/";
  let error = save(&path, address.into(), "test".into(), "test-password", false).unwrap_err();
  assert!(error.starts_with("WEBDAV_HTTP_INSECURE"));
  assert_eq!(save(&path, address.into(), "test".into(), "", true), Err(MISSING));
  assert_eq!(
    save(&path, "https://example.test/dav/".into(), "test".into(), "", false),
    Err(MISSING)
  );
  assert!(!path.exists());
}
