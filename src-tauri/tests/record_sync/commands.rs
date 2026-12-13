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
    "source": "latest", "sha256": digest,
    "conflictBaselines": {"SpiralAbyss": digest}
  }))
  .unwrap();
  assert_eq!(request.conflict_baselines.len(), 1);
  for table in ["GachaRecords", "UserAccount", "Unknown"] {
    let baselines = serde_json::Map::from_iter([(table.to_owned(), serde_json::json!(digest))]);
    let invalid =
      serde_json::json!({"source": "latest", "sha256": digest, "conflictBaselines": baselines});
    assert!(serde_json::from_value::<AdoptionRequest>(invalid).is_err());
  }
  assert!(
    serde_json::from_value::<AdoptionRequest>(serde_json::json!({
      "source": "latest", "sha256": digest,
      "conflictBaselines": {"SpiralAbyss": digest},
      "records": []
    }))
    .is_err()
  );
}

/// 最新拉取的采用重新读取 current；历史采用仍按原 ID 查询，兼容模式不读 current。
/// @since Beta v0.14.2
#[test]
fn adoption_reopens_the_selected_source() {
  let id = "00000000-0000-4000-8000-000000000001";
  let request = |source: &str| {
    serde_json::from_value::<AdoptionRequest>(serde_json::json!({
      "source": source, "sha256": "a".repeat(64), "conflictBaselines": {"RoleCombat":"b".repeat(64)}
    }))
  };
  let latest = request("latest").unwrap();
  assert_eq!(latest.download_id(Some(id), false), Ok(None));
  assert_eq!(latest.download_id(None, false), Err(SNAPSHOT_CHANGED));
  assert_eq!(latest.download_id(Some(id), true), Err(INVALID_ADOPTION));
  let history = request("history").unwrap();
  for mode in [false, true] {
    assert_eq!(history.download_id(Some(id), mode), Ok(Some(id.to_owned())));
    assert_eq!(history.download_id(None, mode), Err(SNAPSHOT_CHANGED));
  }
  assert!(request("unknown").is_err());
}

/// 验证整表默认与逐条例外，拒绝祈愿、重复键和冗余决定。
/// @since Beta v0.14.2
#[test]
fn adoption_distinguishes_bulk_defaults_and_record_exceptions() {
  let digest = "a".repeat(64);
  let row = serde_json::json!({
    "table": "SpiralAbyss", "uid": "123", "id": "1", "recordBaseline": digest,
    "decision": "adoptSnapshot"
  });
  let resolve = |bulk, records| {
    serde_json::from_value::<AdoptionRequest>(serde_json::json!({
      "source": "history", "sha256": digest, "conflictBaselines": bulk, "conflictRecords": records
    }))
    .map_err(|_| INVALID_ADOPTION)?
    .into_policy()
  };
  let (_, policy) = resolve(serde_json::json!({}), vec![row.clone()]).unwrap();
  assert_eq!(policy.records.len(), 1);
  assert_eq!(policy.records.values().next().unwrap().decision, SyncAdoptionDecision::AdoptSnapshot);
  let bulk = serde_json::json!({"SpiralAbyss": digest});
  assert!(resolve(bulk.clone(), vec![row.clone()]).is_err());
  assert!(resolve(serde_json::json!({}), vec![row.clone(), row.clone()]).is_err());
  let mut keep = row.clone();
  keep["decision"] = serde_json::json!("keepLocal");
  let (_, policy) = resolve(bulk, vec![keep]).unwrap();
  assert_eq!(policy.records.values().next().unwrap().decision, SyncAdoptionDecision::KeepLocal);
  let mut wish = row;
  wish["table"] = serde_json::json!("GachaRecords");
  assert!(resolve(serde_json::json!({}), vec![wish]).is_err());
}
/// Windows 和 macOS 主窗口均可双向同步，其他平台和子窗口仍不可调用。
/// @since Beta v0.14.2
#[test]
fn sync_actions_keep_the_platform_and_window_boundary() {
  for (os, allowed) in [
    ("windows", true),
    ("macos", true),
    ("linux", false),
    ("android", false),
    ("ios", false),
    ("", false),
  ] {
    assert_eq!(permits_sync(os, "TeyvatGuide"), allowed);
    for label in ["Sub_window", "mhy_client", "Dev_JSON", "", "teyvatguide"] {
      assert!(!permits_sync(os, label));
    }
  }
}

/// 旧版连接默认使用标准模式，扫描结果不能独自切换上传方式。
/// @since Beta v0.14.2
#[test]
fn append_requires_explicit_connection_mode_and_matching_scan() {
  let mut args = serde_json::json!({
    "address":"https://example.invalid/dav/", "username":"test", "password":null,
    "useProxy":false, "unsafeHttp":false
  });
  let standard: Connection = serde_json::from_value(args.clone()).unwrap();
  let append: PublishExpectation = serde_json::from_str(r#"{"kind":"append"}"#).unwrap();
  assert!(standard.check_publish_mode(&append).is_err());
  assert!(standard.check_publish_mode(&PublishExpectation::Empty).is_ok());
  args["compatibilityMode"] = true.into();
  let compatible: Connection = serde_json::from_value(args).unwrap();
  assert!(compatible.check_publish_mode(&append).is_ok());
  assert!(compatible.check_publish_mode(&PublishExpectation::Empty).is_err());
  assert!(
    serde_json::from_str::<PublishExpectation>(r#"{"kind":"append","snapshotId":"chosen"}"#)
      .is_err()
  );
}
