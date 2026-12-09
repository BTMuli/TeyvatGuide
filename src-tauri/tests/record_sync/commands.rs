//! 记录同步命令契约单元回归；通过 cfg(test) 挂载于 sync::commands::tests。
//! @since Beta v0.14.2

use super::*;

/// 缺省或 null 不触发采用，采用参数不能夹带祈愿、任意表或记录内容。
/// @since Beta v0.14.2
#[test]
fn adoption_requires_explicit_challenge_types() {
  let none = serde_json::from_value::<Option<AdoptionRequest>>(serde_json::Value::Null).unwrap();
  assert!(none.is_none());
  let digest = "a".repeat(64);
  let request = serde_json::from_value::<AdoptionRequest>(serde_json::json!({
    "sha256": digest,
    "conflictBaselines": {"SpiralAbyss": digest}
  }))
  .unwrap();
  assert_eq!(request.conflict_baselines.len(), 1);
  for table in ["GachaRecords", "UserAccount", "Unknown"] {
    let baselines = serde_json::Map::from_iter([(table.to_owned(), serde_json::json!(digest))]);
    let invalid = serde_json::json!({"sha256": digest, "conflictBaselines": baselines});
    assert!(serde_json::from_value::<AdoptionRequest>(invalid).is_err());
  }
  assert!(
    serde_json::from_value::<AdoptionRequest>(serde_json::json!({
      "sha256": digest,
      "conflictBaselines": {"SpiralAbyss": digest},
      "records": []
    }))
    .is_err()
  );
}

/// Windows 和 macOS 主窗口均可双向同步，其他平台和子窗口仍不可调用。
/// @since Beta v0.14.2
#[test]
fn sync_actions_keep_the_platform_and_window_boundary() {
  for (os, publish, pull) in [
    ("windows", true, true),
    ("macos", true, true),
    ("linux", false, false),
    ("android", false, false),
    ("ios", false, false),
    ("", false, false),
  ] {
    assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::Publish), publish);
    assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::CheckPublish), publish);
    assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::Pull), pull);
    assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::TestConnection), pull);
    assert_eq!(permits_sync(os, "TeyvatGuide", SyncAction::Credential), pull);
    for label in ["Sub_window", "mhy_client", "Dev_JSON", "", "teyvatguide"] {
      assert!(!permits_sync(os, label, SyncAction::Publish));
      assert!(!permits_sync(os, label, SyncAction::CheckPublish));
      assert!(!permits_sync(os, label, SyncAction::Pull));
      assert!(!permits_sync(os, label, SyncAction::TestConnection));
      assert!(!permits_sync(os, label, SyncAction::Credential));
    }
  }
}
