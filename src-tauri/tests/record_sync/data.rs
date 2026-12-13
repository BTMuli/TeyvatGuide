//! 记录快照数据层单元回归；通过 cfg(test) 挂载于 sync::data::tests。
//! @since Beta v0.14.2

use super::*;
use serde_json::json;
use sqlx::sqlite::SqlitePoolOptions;

/// 创建仅存在于内存中的测试库，并使用项目现行建表 SQL。
/// @since Beta v0.14.2
async fn pool() -> SqlitePool {
  let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
  sqlx::raw_sql(include_str!("../../../src/plugins/Sqlite/sql/createTable.sql"))
    .execute(&pool)
    .await
    .unwrap();
  pool
}

/// 构造不含任何真实用户资料的祈愿记录。
/// @since Beta v0.14.2
fn gacha(id: &str, uid: &str, name: &str) -> Value {
  json!({"id":id,"uid":uid,"gachaType":"301","uigfType":"301","time":"2026-01-02 03:04:05",
      "itemId":"10001","name":name,"type":"角色","rank":"5","count":"1","updated":"2026-01-02 03:04:05"})
}

/// 构造带楼层和角色的本地资源深渊记录。
/// @since Beta v0.14.2
fn abyss(uid: &str, id: i64) -> Value {
  let rank = json!([{"id":10001,"value":12,"star":5}]).to_string();
  let floors = json!([{"id":12,"isUnlock":1,"winStar":3,"maxStar":3,"buff":["效果"],
      "levels":[{"id":1,"winStar":3,"maxStar":3,"upBattle":{"time":"2026-01-02 03:04:05",
        "characters":[{"id":10001,"level":90,"star":5}],
        "monsters":[{"name":"敌人","icon":"/icon/enemy/test.webp","level":100}]}}]}])
  .to_string();
  json!({"uid":uid,"id":id,"startTime":"2026-01-02 03:04:05","endTime":"2026-01-02 03:04:05",
      "totalBattleTimes":1,"totalWinTimes":1,"maxFloor":"12-3","totalStar":3,"isUnlock":1,
      "revealRank":rank,"defeatRank":rank,"damageRank":rank,"takeDamageRank":rank,
      "normalSkillRank":rank,"energySkillRank":rank,"floors":floors,"skippedFloor":null,"updated":"2026-01-02 03:04:05"})
}

/// 构造完整剧诗统计。
/// @since Beta v0.14.2
fn stat() -> Value {
  json!({"difficulty_id":1,"max_round_id":0,"heraldry":0,"get_medal_round_list":[],"medal_num":0,
      "coin_num":0,"avatar_bonus_num":0,"rent_cnt":0,"tarot_finished_cnt":0})
}

/// 构造含真实字段形状和合成静态资源的剧诗记录。
/// @since Beta v0.14.2
fn combat(uid: &str, id: i64) -> Value {
  let avatar = json!({"avatar_id":10001,"avatar_type":1,"name":"测试角色","element":"Cryo",
      "image":"https://act-webstatic.mihoyo.com/game_record/genshin/character_icon/UI_AvatarIcon_Test.png",
      "level":90,"rarity":5});
  let buff = json!({"name":"测试祝福","icon":"/UI/combat/combatCrown.webp","level":1,
      "level_effect":[{"icon":"","name":"效果","desc":"<color=#3399CC>50%<br />攻击</color>"}]});
  let round = json!({"avatars":[avatar],"choice_cards":[{"icon":"/UI/combat/test.webp","name":"卡片",
      "desc":"普通文字<br>换行","is_enhanced":false,"id":1}],"buffs":[buff],"is_get_medal":true,
      "round_id":1,"finish_time":"1767280000",
      "finish_date_time":{"year":2026,"month":1,"day":2,"hour":3,"minute":4,"second":5},
      "enemies":[{"name":"敌人","icon":"/icon/enemy/test.webp","level":95}],
      "splendour_buff":{"summary":{"desc":"分行\n测试","total_level":1},"buffs":[buff]},
      "is_tarot":false,"tarot_serial_no":0});
  let detail = json!({"rounds_data":[round],"detail_stat":stat(),"lineup_link":"","backup_avatars":[],
      "fight_statisic":{"max_defeat_avatar":null,"max_damage_avatar":null,"max_take_damage_avatar":null,
        "total_coin_consumed":null,"shortest_avatar_list":[],"total_use_time":0,"is_show_battle_stats":false}});
  json!({"uid":uid,"id":id,"startTime":"2026-01-02 03:04:05","endTime":"2026-01-02 03:04:05",
      "hasData":1,"hasDetailData":1,"stat":stat().to_string(),"detail":detail.to_string(),"updated":"2026-01-02 03:04:05"})
}

/// 构造含队伍、最佳伤害、赋光、颜色文字和 CDN 图像的危战记录。
/// @since Beta v0.14.2
fn challenge(uid: &str, id: i64, name: &str) -> Value {
  let image =
    "https://act-webstatic.mihoyo.com/game_record/genshin/character_icon/UI_AvatarIcon_Test.png";
  let side_icon = "https://act-webstatic.mihoyo.com/game_record/genshin/character_side_icon/UI_AvatarIcon_Side_Test.png";
  let monster_icon = "https://fastcdn.mihoyo.com/static-resource-v2/2026/01/02/abc_123.png";
  let single = json!({
      "best":{"difficulty":6,"second":12,"icon":"/icon/challenge/UI_LeyLineChallenge_Medal_6.webp"},
      "has_data":true,"challenge":[{"name":"敌人","second":12,
        "teams":[{"avatar_id":10001,"name":"角色","element":"Cryo","image":image,"level":90,"rarity":5,"rank":1}],
        "best_avatar":[{"avatar_id":10001,"side_icon":side_icon,"dps":"1000","type":1}],
        "monster":{"name":"敌人","level":100,"icon":monster_icon,
          "desc":["生命值<color=#3399CCFF>50%</color>","效果"],
          "tags":[{"type":"0","desc":"{SPRITE_PRESET#11001}元素"}],"monster_id":101}}]});
  let mp = json!({"best":null,"has_data":false,"challenge":[]});
  let blings = json!([{"avatar_id":10001,"name":"角色","element":"Cryo","image":image,
      "side_icon":side_icon,"rarity":5,"is_plus":true}]);
  json!({"uid":uid,"id":id,"startTime":"2026-01-02 03:04:05","endTime":"2026-01-02 03:04:05",
      "name":name,"single":single.to_string(),"mp":mp.to_string(),"blings":blings.to_string(),
      "updated":"2026-01-02 03:04:05"})
}

/// 构造四表快照信封。
/// @since Beta v0.14.2
fn snapshot(g: Vec<Value>, a: Vec<Value>, c: Vec<Value>, h: Vec<Value>) -> String {
  json!({"version":SNAPSHOT_VERSION,"tables":{"GachaRecords":g,"SpiralAbyss":a,"RoleCombat":c,"HardChallenge":h}})
    .to_string()
}

/// 独立统计夹具中的 JSON 值，不使用生产解码计数。
/// @since Beta v0.14.2
fn count_fixture_nodes(value: &Value) -> usize {
  1 + match value {
    Value::Array(entries) => entries.iter().map(count_fixture_nodes).sum::<usize>(),
    Value::Object(entries) => entries.values().map(count_fixture_nodes).sum::<usize>(),
    _ => 0,
  }
}

/// 独立统计已生成快照的外层与所有嵌套 JSON 节点。
/// @since Beta v0.14.2
fn count_wire_nodes(wire: &str) -> (Value, usize) {
  let root: Value = serde_json::from_str(wire).unwrap();
  let mut nodes = count_fixture_nodes(&root);
  for table in TABLES {
    for row in root["tables"][table.name].as_array().unwrap() {
      for column in table.columns.iter().filter(|column| column.kind == Kind::Json) {
        let nested: Value = serde_json::from_str(row[column.name].as_str().unwrap()).unwrap();
        nodes += count_fixture_nodes(&nested);
      }
    }
  }
  (root, nodes)
}

/// 生产导出路径使用独立节点与行数预算，并保留可证明等价的记录值。
/// @since Beta v0.14.2
#[test]
fn constructed_snapshot_matches_wire_validation_and_budgets() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let input = snapshot(
      vec![gacha("100", "123456789", "O'Brien")],
      vec![abyss("123456789", 1)],
      vec![combat("123456789", 1)],
      vec![challenge("123456789", 1, "合成期次")],
    );
    import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();

    let exported = export_from_pool_with_limits(&db, usize::MAX, 4).await.unwrap();
    let (root, nodes) = count_wire_nodes(&exported);
    let expected: Value = serde_json::from_str(&input).unwrap();
    assert_eq!(root["tables"], expected["tables"]);
    assert!(validate_snapshot_with_limits(&exported, nodes, 4).is_ok());
    assert_eq!(export_from_pool_with_limits(&db, nodes - 1, 4).await.unwrap_err(), LIMIT);
    assert_eq!(export_from_pool_with_limits(&db, nodes, 3).await.unwrap_err(), LIMIT);
    assert_eq!(export_from_pool_with_limits(&db, nodes, 4).await.unwrap(), exported);
    assert_eq!(export_from_pool_with_limits(&db, nodes + 1, 4).await.unwrap(), exported);
  });
}

/// 导出只投影掉本机扩展；缺失业务字段不因预算核对而补入，源库原值不变。
/// @since Beta v0.14.2
#[test]
fn production_export_budget_counts_normalized_wire_without_rewriting_source() {
  tauri::async_runtime::block_on(async {
    for remove_extra in [false, true] {
      let db = pool().await;
      let mut legacy = challenge("123456789", 1, "规范化期次");
      let mut single = parse_nested(&legacy["single"]).unwrap();
      single["best"]["icon"] = json!("https://unlisted.example/art.png?key=LOCAL_IMAGE_SENTINEL");
      if remove_extra {
        single["PRIVATE_LOCAL_OBJECT"] = json!({"nested":[1,2,3]});
      }
      legacy["single"] = json!(single.to_string());
      seed_legacy_local(&db, &TABLES[3], &legacy).await;

      let raw_wire = snapshot(vec![], vec![], vec![], vec![legacy.clone()]);
      let (_, raw_nodes) = count_wire_nodes(&raw_wire);
      let exported = export_from_pool_with_limits(&db, usize::MAX, 1).await.unwrap();
      let (root, normalized_nodes) = count_wire_nodes(&exported);
      let normalized: Value =
        serde_json::from_str(root["tables"]["HardChallenge"][0]["single"].as_str().unwrap())
          .unwrap();
      assert_eq!(normalized["best"]["icon"], json!(IMAGE_PLACEHOLDER));
      assert!(!exported.contains("LOCAL_IMAGE_SENTINEL"));
      assert!(normalized.get("PRIVATE_LOCAL_OBJECT").is_none());
      if remove_extra {
        assert!(normalized_nodes < raw_nodes);
      } else {
        assert_eq!(normalized_nodes, raw_nodes);
      }
      assert_eq!(
        export_from_pool_with_limits(&db, normalized_nodes - 1, 1).await.unwrap_err(),
        LIMIT
      );
      assert_eq!(export_from_pool_with_limits(&db, normalized_nodes, 1).await.unwrap(), exported);
      assert_eq!(
        export_from_pool_with_limits(&db, normalized_nodes + 1, 1).await.unwrap(),
        exported
      );
      assert_legacy_retained(&db, &TABLES[3], &legacy).await;
    }
  });
}

/// 单次有界读取仍保留 SYNC_LIMIT；等价编码投影后的字段膨胀仍被拒绝且不改写原库。
/// @since Beta v0.14.2
#[test]
fn production_export_enforces_field_limit_before_and_after_normalization() {
  tauri::async_runtime::block_on(async {
    let oversized_db = pool().await;
    let mut wish = gacha("100", "123456789", "测试");
    wish["name"] = json!("x".repeat(MAX_FIELD_BYTES + 1));
    seed_legacy_local(&oversized_db, &TABLES[0], &wish).await;
    assert_eq!(export_from_pool(&oversized_db).await.unwrap_err(), LIMIT);
    assert_eq!(
      sqlx::query_scalar::<_, i64>("SELECT length(CAST(name AS BLOB)) FROM GachaRecords")
        .fetch_one(&oversized_db)
        .await
        .unwrap(),
      (MAX_FIELD_BYTES + 1) as i64
    );

    let normalized_db = pool().await;
    let mut row = challenge("123456789", 1, "字段边界");
    let mut single = parse_nested(&row["single"]).unwrap();
    single["challenge"][0]["best_avatar"][0]["dps"] = json!(1234567);
    single["challenge"][0]["name"] = json!("");
    let remaining = MAX_FIELD_BYTES - single.to_string().len();
    single["challenge"][0]["name"] = json!("x".repeat(remaining));
    let raw = single.to_string();
    assert_eq!(raw.len(), MAX_FIELD_BYTES);
    row["single"] = json!(raw);
    seed_legacy_local(&normalized_db, &TABLES[3], &row).await;
    // 数字 DPS 转为等价文本会增加引号；规范化后的字段仍须拒绝超限。
    assert_eq!(export_from_pool(&normalized_db).await.unwrap_err(), LIMIT);
    assert_legacy_retained(&normalized_db, &TABLES[3], &row).await;
  });
}

/// 单人、联机均可省略最佳项，导出和拉取保留另一模式的成绩及两边的原始字段。
/// @since Beta v0.14.2
#[test]
fn challenge_best_omission_roundtrips_in_either_mode() {
  tauri::async_runtime::block_on(async {
    for (empty, played) in [("single", "mp"), ("mp", "single")] {
      let mut row = challenge("123456789", 1, "单模式战绩");
      row[played] = row["single"].clone();
      row[empty] = json!(r#"{"has_data":false,"challenge":[]}"#);
      let source = pool().await;
      let target = pool().await;
      seed_legacy_local(&source, &TABLES[3], &row).await;
      let wire = export_from_pool(&source).await.unwrap();
      assert_eq!(wire, snapshot(vec![], vec![], vec![], vec![row.clone()]));
      let records = validate_snapshot(&wire).unwrap();
      assert_eq!(import_into_pool(&target, &records).await.unwrap().hard_challenge.inserted, 1);
      assert_eq!(import_into_pool(&target, &records).await.unwrap().hard_challenge.identical, 1);
      assert_legacy_retained(&source, &TABLES[3], &row).await;
      assert_legacy_retained(&target, &TABLES[3], &row).await;
    }
  });
}

/// 缺失和显式 null 保持不同，默认拉取不覆盖，确认采用后保留远端缺失状态。
/// @since Beta v0.14.2
#[test]
fn challenge_best_omission_preserves_conflicts_until_adoption() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let mut local = challenge("123456789", 1, "无最佳成绩");
    local["single"] = local["mp"].clone();
    seed_legacy_local(&db, &TABLES[3], &local).await;
    let mut remote = local.clone();
    remote["single"] = json!(r#"{"has_data":false,"challenge":[]}"#);
    remote["mp"] = remote["single"].clone();
    let wire = snapshot(vec![], vec![], vec![], vec![remote.clone()]);
    let preview = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
    assert_eq!(preview.hard_challenge.conflicts, 1);
    assert_legacy_retained(&db, &TABLES[3], &local).await;
    let adopted = adopt_from_pool(&db, &wire, &preview.conflict_baselines).await.unwrap();
    assert_eq!(adopted.hard_challenge.adopted, 1);
    assert_legacy_retained(&db, &TABLES[3], &remote).await;
  });
}

/// 无论 has_data 取值如何，只有最佳项可省略，且不能用未知键占位。
/// @since Beta v0.14.2
#[test]
fn challenge_best_is_the_only_optional_mode_field() {
  let mut row = challenge("123456789", 1, "历史战绩");
  let mut single = parse_nested(&row["single"]).unwrap();
  single.as_object_mut().unwrap().remove("best");
  row["single"] = json!(single.to_string());
  validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap();
  for invalid in [
    json!({"challenge":[]}),
    json!({"has_data":false}),
    json!({"has_data":false,"challenge":[],"extra":null}),
    json!({"has_data":false,"challenge":[],"best":false}),
  ] {
    row["mp"] = json!(invalid.to_string());
    let wire = snapshot(vec![], vec![], vec![], vec![row.clone()]);
    assert!(validate_snapshot(&wire).unwrap_err().starts_with("SYNC_INVALID：HardChallenge.mp"));
  }
}

/// 最佳项存在时仍须完整，导出、导入和采用均在写库前拒绝缺失用时的成绩。
/// @since Beta v0.14.2
#[test]
fn incomplete_challenge_best_is_rejected_without_database_change() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let mut row = challenge("123456789", 1, "缺失用时");
    let mut single = parse_nested(&row["single"]).unwrap();
    single["best"].as_object_mut().unwrap().remove("second");
    row["single"] = json!(single.to_string());
    seed_legacy_local(&db, &TABLES[3], &row).await;
    let payload = snapshot(vec![], vec![], vec![], vec![row.clone()]);
    let expected_error = validate_snapshot(&payload).unwrap_err();
    assert!(expected_error.starts_with("SYNC_INVALID：HardChallenge.single.best.second"));

    let instances = DbInstances::default();
    instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
    let import_error = import_sync_snapshot_internal(&instances, &payload).await.err().unwrap();
    assert_eq!(import_error, expected_error);
    let expected = BTreeMap::from([(SyncChallengeTable::HardChallenge, "0".repeat(64))]);
    let adopt_error =
      adopt_sync_snapshot_internal(&instances, &payload, &expected).await.err().unwrap();
    assert_eq!(adopt_error, expected_error);
    assert_eq!(export_from_pool(&db).await.unwrap_err(), expected_error);
    assert_legacy_retained(&db, &TABLES[3], &row).await;
  });
}

/// 普通行和内嵌 JSON 共用同一个预算，多条记录不能各自重置预算。
/// @since Beta v0.14.2
#[test]
fn snapshot_decode_budget_counts_embedded_fields_across_tables() {
  let theatre = combat("123456789", 1);
  let trial = challenge("123456789", 2, "合成期次");
  let nested = ["stat", "detail"]
    .iter()
    .map(|field| &theatre[*field])
    .chain(["single", "mp", "blings"].iter().map(|field| &trial[*field]))
    .map(|text| serde_json::from_str::<Value>(text.as_str().unwrap()).unwrap())
    .map(|value| count_fixture_nodes(&value))
    .sum::<usize>();
  let wire = snapshot(vec![], vec![], vec![theatre], vec![trial]);
  let outer = count_fixture_nodes(&serde_json::from_str(&wire).unwrap());
  assert!(validate_snapshot_with_limits(&wire, outer + nested, 2).is_ok());
  assert_eq!(
    validate_snapshot_with_limits(&wire, outer + nested - 1, 2).err().as_deref(),
    Some(LIMIT)
  );
}

/// 行数预算在各表之间共享，使用小规模合法行核对边界。
/// @since Beta v0.14.2
#[test]
fn snapshot_decode_budget_counts_rows_across_tables() {
  let wire =
    snapshot(vec![gacha("100", "123456789", "测试")], vec![abyss("123456789", 1)], vec![], vec![]);
  assert!(validate_snapshot_with_limits(&wire, 1024, 2).is_ok());
  assert_eq!(validate_snapshot_with_limits(&wire, 1024, 1).err().as_deref(), Some(LIMIT));
}

/// 不解析未知字段的值或在标量位置出现的容器。
/// @since Beta v0.14.2
#[test]
fn snapshot_decode_budget_rejects_unknown_shapes_before_their_children() {
  let unknown = r#"{"version":3,"tables":{"Other":[0,1,2]}}"#;
  assert_eq!(validate_snapshot_with_limits(unknown, 3, 1).unwrap_err(), INVALID);
  let unknown_column = r#"{"version":3,"tables":{"GachaRecords":[{"extra":[0,1,2]}]}}"#;
  assert_eq!(validate_snapshot_with_limits(unknown_column, 5, 1).unwrap_err(), INVALID);
  let non_scalar = r#"{"version":3,"tables":{"GachaRecords":[{"name":[0,1,2]}]}}"#;
  assert_eq!(validate_snapshot_with_limits(non_scalar, 6, 1).unwrap_err(), INVALID);
}

/// 四表往返保留字节值；再次导入视为相同而非覆盖。
/// @since Beta v0.14.2
#[test]
fn four_table_round_trip_is_insert_only_and_idempotent() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let input = snapshot(
      vec![gacha("100", "123456789", "测试")],
      vec![abyss("123456789", 1)],
      vec![combat("123456789", 1)],
      vec![challenge("123456789", 1, "第一期")],
    );
    let first = import_into_pool(&source, &validate_snapshot(&input).unwrap()).await.unwrap();
    assert_eq!(first.gacha_records.inserted, 1);
    assert_eq!(first.spiral_abyss.inserted, 1);
    assert_eq!(first.role_combat.inserted, 1);
    assert_eq!(first.hard_challenge.inserted, 1);
    let exported = export_from_pool(&source).await.unwrap();
    assert_eq!(serde_json::from_str::<Value>(&exported).unwrap()["version"], json!(3));
    let destination = pool().await;
    let records = validate_snapshot(&exported).unwrap();
    let added = import_into_pool(&destination, &records).await.unwrap();
    assert_eq!(added.hard_challenge.inserted, 1);
    let same = import_into_pool(&destination, &records).await.unwrap();
    assert_eq!(same.gacha_records.identical, 1);
    assert_eq!(same.spiral_abyss.identical, 1);
    assert_eq!(same.role_combat.identical, 1);
    assert_eq!(same.hard_challenge.identical, 1);
    assert_eq!(
      serde_json::from_str::<Value>(&export_from_pool(&destination).await.unwrap()).unwrap(),
      serde_json::from_str::<Value>(&exported).unwrap()
    );
  });
}

/// 普通拉取只补缺并返回可复用的完整本机冲突基线，不默认采用任何战绩。
/// @since Beta v0.14.2
#[test]
fn adoption_baselines_are_stable_after_default_missing_inserts() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let local = snapshot(vec![], vec![abyss(uid, 1)], vec![], vec![]);
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut remote = abyss(uid, 1);
    remote["totalStar"] = json!(30);
    let incoming = snapshot(vec![], vec![remote.clone(), abyss(uid, 2)], vec![], vec![]);
    let rows = validate_snapshot(&incoming).unwrap();
    let first = serde_json::to_value(import_into_pool(&db, &rows).await.unwrap()).unwrap();
    assert_eq!(first["spiralAbyss"]["adopted"], json!(0));
    assert_eq!(first["spiralAbyss"]["inserted"], json!(1));
    assert_eq!(first["spiralAbyss"]["conflicts"], json!(1));
    let baselines = first["conflictBaselines"].as_object().unwrap();
    assert_eq!(baselines.len(), 3);
    for table in ["SpiralAbyss", "RoleCombat", "HardChallenge"] {
      let digest = baselines[table].as_str().unwrap();
      assert_eq!(digest.len(), 64);
      assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    assert!(!baselines.contains_key("GachaRecords"));
    let reversed = snapshot(vec![], vec![abyss(uid, 2), remote], vec![], vec![]);
    let second = serde_json::to_value(
      import_into_pool(&db, &validate_snapshot(&reversed).unwrap()).await.unwrap(),
    )
    .unwrap();
    assert_eq!(first["conflictBaselines"], second["conflictBaselines"]);
    let star: i64 = sqlx::query_scalar("SELECT totalStar FROM SpiralAbyss WHERE id=1")
      .fetch_one(&db)
      .await
      .unwrap();
    assert_eq!(star, 3);
  });
}

/// 明确选择只采用该类型的既有冲突，不改祈愿、未选类型或另一 UID 的同一期次。
/// @since Beta v0.14.2
#[test]
fn adoption_updates_only_selected_existing_challenges() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let other_uid = "987654321";
    let local = snapshot(
      vec![gacha("100", uid, "冷刃")],
      vec![abyss(uid, 1), abyss(other_uid, 1)],
      vec![combat(uid, 1)],
      vec![challenge(uid, 1, "本机")],
    );
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut remote_abyss = abyss(uid, 1);
    remote_abyss["totalStar"] = json!(30);
    remote_abyss["updated"] = json!("2025-01-02 03:04:05");
    let mut remote_combat = combat(uid, 1);
    remote_combat["hasData"] = json!(0);
    let incoming = snapshot(
      vec![gacha("100", uid, "无锋剑")],
      vec![remote_abyss.clone()],
      vec![remote_combat],
      vec![challenge(uid, 1, "远端")],
    );
    let baselines = import_into_pool(&db, &validate_snapshot(&incoming).unwrap())
      .await
      .unwrap()
      .conflict_baselines;
    let expected = BTreeMap::from([(
      SyncChallengeTable::SpiralAbyss,
      baselines[&SyncChallengeTable::SpiralAbyss].clone(),
    )]);
    let instances = DbInstances::default();
    instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
    let adopted = adopt_sync_snapshot_internal(&instances, &incoming, &expected).await.unwrap();
    assert_eq!(adopted.spiral_abyss.adopted, 1);
    assert_eq!(adopted.spiral_abyss.conflicts, 0);
    assert_eq!(adopted.gacha_records.conflicts, 1);
    assert_eq!(adopted.role_combat.conflicts, 1);
    assert_eq!(adopted.hard_challenge.conflicts, 1);
    assert_eq!(adopted.conflict_details.len(), 3);
    assert!(adopted.conflict_details.iter().all(|detail| detail.table != "SpiralAbyss"));
    assert_eq!(
      adopted.conflict_baselines[&SyncChallengeTable::SpiralAbyss],
      conflict_baseline(&TABLES[1], vec![])
    );
    assert_eq!(
      export_from_pool(&db).await.unwrap(),
      snapshot(
        vec![gacha("100", uid, "冷刃")],
        vec![remote_abyss, abyss(other_uid, 1)],
        vec![combat(uid, 1)],
        vec![challenge(uid, 1, "本机")],
      )
    );
  });
}

/// 采用只替换战绩详情并保留本机阵容外链、额外列和行身份，不合并其他详情键。
/// @since Beta v0.14.2
#[test]
fn adoption_preserves_extensions_and_lineup_without_merging_details() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let local = combat(uid, 1);
    let initial = snapshot(vec![], vec![], vec![local.clone()], vec![]);
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
    sqlx::query("ALTER TABLE RoleCombat ADD COLUMN local_note TEXT NOT NULL DEFAULT 'default'")
      .execute(&db)
      .await
      .unwrap();
    let link = "https://example.invalid/LOCAL_LINK_SENTINEL?quote='";
    let mut local_detail = parse_nested(&local["detail"]).unwrap();
    local_detail["lineup_link"] = json!(link);
    local_detail["local_only"] = json!("DO_NOT_MERGE_SENTINEL");
    sqlx::query("UPDATE RoleCombat SET detail=$1, local_note=$2")
      .bind(local_detail.to_string())
      .bind("LOCAL_COLUMN_SENTINEL")
      .execute(&db)
      .await
      .unwrap();
    let before_rowid: i64 =
      sqlx::query_scalar("SELECT rowid FROM RoleCombat").fetch_one(&db).await.unwrap();
    let mut remote = combat(uid, 1);
    let mut remote_detail = parse_nested(&remote["detail"]).unwrap();
    remote_detail["rounds_data"][0]["is_get_medal"] = json!(false);
    remote["detail"] = json!(remote_detail.to_string());
    remote["updated"] = json!("2025-01-02 03:04:05");
    let incoming = snapshot(vec![], vec![], vec![remote], vec![]);
    let rows = validate_snapshot(&incoming).unwrap();
    let baseline = import_into_pool(&db, &rows).await.unwrap();
    let expected = BTreeMap::from([(
      SyncChallengeTable::RoleCombat,
      baseline.conflict_baselines[&SyncChallengeTable::RoleCombat].clone(),
    )]);
    let adopted = import_into_pool_with_policy(
      &db,
      &rows,
      Some(&expected),
      MAX_IMPORT_COMPARISON_BYTES,
      Instant::now() + IMPORT_DURATION,
    )
    .await
    .unwrap();
    assert_eq!(adopted.role_combat.adopted, 1);
    let (rowid, detail, note): (i64, String, String) =
      sqlx::query_as("SELECT rowid, detail, local_note FROM RoleCombat")
        .fetch_one(&db)
        .await
        .unwrap();
    remote_detail["lineup_link"] = json!(link);
    assert_eq!(serde_json::from_str::<Value>(&detail).unwrap(), remote_detail);
    assert_eq!(rowid, before_rowid);
    assert_eq!(note, "LOCAL_COLUMN_SENTINEL");
    assert!(!serde_json::to_string(&adopted).unwrap().contains("SENTINEL"));
    let next = import_into_pool(&db, &rows).await.unwrap();
    assert_eq!(next.role_combat.identical, 1);
    assert_eq!(next.conflict_baselines, adopted.conflict_baselines);
  });
}

/// 缺省摘要与显式 null 仍是详情差异；采用保留本机外链并完整接收远端详情。
/// @since Beta v0.14.2
#[test]
fn role_combat_normalized_comparison_and_adoption_preserve_local_lineup() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let link = "https://example.invalid/local-lineup";
    let mut local = combat(uid, 1);
    let mut local_detail = parse_nested(&local["detail"]).unwrap();
    local_detail["lineup_link"] = json!(link);
    local_detail["fight_statisic"].as_object_mut().unwrap().remove("max_defeat_avatar");
    local["detail"] = json!(local_detail.to_string());
    seed_legacy_local(&db, &TABLES[2], &local).await;
    let local_detail_before = local["detail"].clone();
    let local_has_detail_before: i64 =
      sqlx::query_scalar("SELECT hasDetailData FROM main.RoleCombat WHERE uid=$1 AND id=$2")
        .bind(uid)
        .bind(1_i64)
        .fetch_one(&db)
        .await
        .unwrap();

    let mut remote = combat(uid, 1);
    remote["hasDetailData"] = json!(0);
    let incoming = snapshot(vec![], vec![], vec![remote.clone()], vec![]);
    let rows = validate_snapshot(&incoming).unwrap();
    let rows_before = rows.clone();
    let local_before_detail = parse_nested(&local_detail_before).unwrap();
    assert!(local_before_detail["fight_statisic"].get("max_defeat_avatar").is_none());
    let remote_detail = parse_nested(&remote["detail"]).unwrap();
    assert!(remote_detail["fight_statisic"].get("max_defeat_avatar").is_some_and(Value::is_null));
    let preview = import_into_pool(&db, &rows).await.unwrap();
    let preview_json = serde_json::to_value(&preview).unwrap();
    assert_eq!(preview.role_combat.conflicts, 1);
    assert_eq!(
      preview_json["conflictDetails"][0]["changes"],
      json!([
        {"field":"hasDetailData","values":{"local":true,"snapshot":false}},
        {"field":"detail"}
      ])
    );
    let local_after_preview: (i64, String) =
      sqlx::query_as("SELECT hasDetailData, detail FROM main.RoleCombat WHERE uid=$1 AND id=$2")
        .bind(uid)
        .bind(1_i64)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(local_after_preview.0, local_has_detail_before);
    assert_eq!(local_after_preview.1, local_detail_before.as_str().unwrap());

    let expected = BTreeMap::from([(
      SyncChallengeTable::RoleCombat,
      preview.conflict_baselines[&SyncChallengeTable::RoleCombat].clone(),
    )]);
    let adopted = adopt_from_pool(&db, &incoming, &expected).await.unwrap();
    assert_eq!(adopted.role_combat.adopted, 1);
    assert_eq!(adopted.role_combat.conflicts, 0);
    let (stored_has_detail_data, stored_detail): (i64, String) =
      sqlx::query_as("SELECT hasDetailData, detail FROM main.RoleCombat WHERE uid=$1 AND id=$2")
        .bind(uid)
        .bind(1_i64)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored_has_detail_data, 0);
    let mut expected_detail = parse_nested(&remote["detail"]).unwrap();
    expected_detail["lineup_link"] = json!(link);
    assert_eq!(serde_json::from_str::<Value>(&stored_detail).unwrap(), expected_detail);
    assert!(expected_detail["fight_statisic"].get("max_defeat_avatar").is_some_and(Value::is_null));

    let repeated = import_into_pool(&db, &rows).await.unwrap();
    assert_eq!(repeated.role_combat.identical, 1);
    assert_eq!(repeated.role_combat.conflicts, 0);
    assert_eq!(rows, rows_before);
  });
}

/// 首次和兼容上传跳过业务指纹，仍生成完全相同的已校验快照。
/// @since Beta v0.14.2
#[test]
fn only_existing_publications_need_a_business_fingerprint() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    seed_legacy_local(&db, &TABLES[0], &gacha("1", "123456789", "测试")).await;
    let fresh = export_from_pool_prepared(&db, false).await.unwrap();
    let existing = export_from_pool_prepared(&db, true).await.unwrap();
    assert!(fresh.fingerprint.is_none());
    assert_eq!(fresh.snapshot, existing.snapshot);
    assert!(
      existing
        .fingerprint
        .unwrap()
        .matches(&validate_snapshot_fingerprint(&fresh.snapshot).unwrap())
    );
  });
}

/// 使用真实数据入口，仅替换 SQL 插件提供的池状态，不绕过采用参数或快照校验。
/// @since Beta v0.14.2
async fn adopt_from_pool(
  db: &SqlitePool,
  snapshot: &str,
  expected: &SyncConflictBaselines,
) -> Result<SyncImportStats, String> {
  let instances = DbInstances::default();
  instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
  adopt_sync_snapshot_internal(&instances, snapshot, expected).await
}

/// 完整采用不受 20 条明细限制；已补缺后又消失的各类行也绝不在采用时重插。
/// @since Beta v0.14.2
#[test]
fn adoption_covers_full_sets_without_inserting_and_replay_never_writes() {
  tauri::async_runtime::block_on(async {
    use std::sync::{
      Arc,
      atomic::{AtomicUsize, Ordering},
    };
    let db = pool().await;
    let uid = "123456789";
    let amount = MAX_CONFLICT_DETAILS + 3;
    let local = snapshot(
      vec![gacha("100", uid, "冷刃")],
      (1..=amount).map(|id| abyss(uid, id as i64)).collect(),
      vec![combat(uid, 1)],
      vec![challenge(uid, 1, "本机")],
    );
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut remote_abyss: Vec<_> = (1..=amount)
      .map(|id| {
        let mut row = abyss(uid, id as i64);
        row["totalStar"] = json!(30);
        row
      })
      .collect();
    remote_abyss.push(abyss(uid, 999));
    let mut remote_combat = combat(uid, 1);
    remote_combat["hasData"] = json!(0);
    let incoming = snapshot(
      vec![gacha("100", uid, "无锋剑"), gacha("200", uid, "新增")],
      remote_abyss,
      vec![remote_combat, combat(uid, 999)],
      vec![challenge(uid, 1, "远端"), challenge(uid, 999, "新增")],
    );
    let rows = validate_snapshot(&incoming).unwrap();
    let first = import_into_pool(&db, &rows).await.unwrap();
    assert_eq!(first.conflict_details.len(), MAX_CONFLICT_DETAILS);
    assert_eq!(first.omitted_conflicts, (amount + 3 - MAX_CONFLICT_DETAILS) as u64);
    for table in TABLES {
      assert!(first.conflict_details.iter().any(|detail| detail.table == table.name));
    }
    let mut reversed = rows.clone();
    reversed[1].reverse();
    let reverse = import_into_pool(&db, &reversed).await.unwrap();
    assert_eq!(first.conflict_baselines, reverse.conflict_baselines);
    sqlx::raw_sql(
      "DELETE FROM GachaRecords WHERE id='200';
        DELETE FROM SpiralAbyss WHERE id=999; DELETE FROM RoleCombat WHERE id=999;
        DELETE FROM HardChallenge WHERE id=999;",
    )
    .execute(&db)
    .await
    .unwrap();
    let adopted = adopt_from_pool(&db, &incoming, &first.conflict_baselines).await.unwrap();
    assert_eq!(adopted.spiral_abyss.adopted, amount as u64);
    assert_eq!(adopted.role_combat.adopted, 1);
    assert_eq!(adopted.hard_challenge.adopted, 1);
    assert_eq!(adopted.gacha_records.adopted, 0);
    assert_eq!(adopted.gacha_records.conflicts, 1);
    assert_eq!(adopted.conflict_details.len(), 1);
    assert_eq!(adopted.omitted_conflicts, 0);
    for stats in
      [&adopted.gacha_records, &adopted.spiral_abyss, &adopted.role_combat, &adopted.hard_challenge]
    {
      assert_eq!(stats.inserted, 0);
    }
    for (table, expected) in
      [("GachaRecords", 1), ("SpiralAbyss", amount as i64), ("RoleCombat", 1), ("HardChallenge", 1)]
    {
      let sql = format!("SELECT count(*) FROM main.\"{table}\"");
      assert_eq!(
        sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql)).fetch_one(&db).await.unwrap(),
        expected
      );
    }
    let after = export_from_pool(&db).await.unwrap();
    let writes = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&writes);
    let mut conn = db.acquire().await.unwrap();
    conn.lock_handle().await.unwrap().set_update_hook(move |_| {
      observed.fetch_add(1, Ordering::Relaxed);
    });
    drop(conn);
    assert_eq!(
      adopt_from_pool(&db, &incoming, &first.conflict_baselines).await.err().as_deref(),
      Some(CONFLICT_STALE)
    );
    let repeat = adopt_from_pool(&db, &incoming, &adopted.conflict_baselines).await.unwrap();
    assert_eq!(
      repeat.spiral_abyss.adopted + repeat.role_combat.adopted + repeat.hard_challenge.adopted,
      0
    );
    assert_eq!(repeat.conflict_baselines, adopted.conflict_baselines);
    assert_eq!(writes.load(Ordering::Relaxed), 0);
    let mut conn = db.acquire().await.unwrap();
    conn.lock_handle().await.unwrap().remove_update_hook();
    drop(conn);
    assert_eq!(export_from_pool(&db).await.unwrap(), after);
  });
}

/// 未展示的后表冲突发生原始字段变化，或冲突集合缩小时，前表已执行的更新全部回滚。
/// @since Beta v0.14.2
#[test]
fn adoption_stale_hidden_conflict_rolls_back_earlier_updates() {
  tauri::async_runtime::block_on(async {
    use std::sync::{
      Arc,
      atomic::{AtomicBool, Ordering},
    };
    let db = pool().await;
    let uid = "123456789";
    let amount = MAX_CONFLICT_DETAILS + 3;
    let local = snapshot(
      vec![],
      vec![abyss(uid, 1)],
      vec![],
      (1..=amount).map(|id| challenge(uid, id as i64, "本机")).collect(),
    );
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut spiral = abyss(uid, 1);
    spiral["totalStar"] = json!(30);
    let incoming = snapshot(
      vec![],
      vec![spiral],
      vec![],
      (1..=amount).map(|id| challenge(uid, id as i64, "远端")).collect(),
    );
    let rows = validate_snapshot(&incoming).unwrap();
    for field in ["updated", "name"] {
      let preview = import_into_pool(&db, &rows).await.unwrap();
      assert!(preview.omitted_conflicts > 0);
      assert!(preview.conflict_details.iter().all(|detail| detail.id != amount.to_string()));
      let sql = match field {
        "updated" => "UPDATE HardChallenge SET updated='2026-02-03 04:05:06' WHERE id=$1",
        _ => "UPDATE HardChallenge SET name='远端' WHERE id=$1",
      };
      sqlx::query(sql).bind(amount as i64).execute(&db).await.unwrap();
      let before = export_from_pool(&db).await.unwrap();
      let observed = Arc::new(AtomicBool::new(false));
      let hook = Arc::clone(&observed);
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().set_update_hook(move |_| {
        hook.store(true, Ordering::Relaxed);
      });
      drop(conn);
      assert_eq!(
        adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.err().as_deref(),
        Some(CONFLICT_STALE)
      );
      assert!(observed.load(Ordering::Relaxed));
      let mut conn = db.acquire().await.unwrap();
      conn.lock_handle().await.unwrap().remove_update_hook();
      drop(conn);
      assert_eq!(export_from_pool(&db).await.unwrap(), before);
    }
  });
}

/// 同批采用时分别保留本机缺失、非空和 null 的阵容链接，远端空串只用于同步。
/// @since Beta v0.14.2
#[test]
fn adoption_preserves_absent_and_existing_local_lineups() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let link = "https://example.invalid/LOCAL_LINK_SENTINEL?quote='";
    let mut remote = Vec::new();
    for id in [1, 2, 3] {
      let mut row = combat(uid, id);
      let mut detail = parse_nested(&row["detail"]).unwrap();
      if id == 1 {
        detail.as_object_mut().unwrap().remove("lineup_link");
      } else if id == 2 {
        detail["lineup_link"] = json!(link);
      } else {
        detail["lineup_link"] = Value::Null;
        detail["detail_stat"] = Value::Null;
        let round = detail["rounds_data"][0].as_object_mut().unwrap();
        round.remove("is_tarot");
        round.remove("tarot_serial_no");
      }
      row["detail"] = json!(detail.to_string());
      seed_legacy_local(&db, &TABLES[2], &row).await;
      let mut incoming = combat(uid, id);
      incoming["hasDetailData"] = json!(0);
      remote.push(incoming);
    }
    let incoming = snapshot(vec![], vec![], remote, vec![]);
    let rows = validate_snapshot(&incoming).unwrap();
    let preview = import_into_pool(&db, &rows).await.unwrap();
    assert_eq!(preview.role_combat.conflicts, 3);
    let adopted = adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.unwrap();
    assert_eq!(adopted.role_combat.adopted, 3);
    let stored: Vec<String> = sqlx::query_scalar("SELECT detail FROM main.RoleCombat ORDER BY id")
      .fetch_all(&db)
      .await
      .unwrap();
    assert!(serde_json::from_str::<Value>(&stored[0]).unwrap().get("lineup_link").is_none());
    assert_eq!(serde_json::from_str::<Value>(&stored[1]).unwrap()["lineup_link"], link);
    assert_eq!(
      serde_json::from_str::<Value>(&stored[2]).unwrap().get("lineup_link"),
      Some(&Value::Null)
    );
    assert_eq!(import_into_pool(&db, &rows).await.unwrap().role_combat.identical, 3);
    assert!(!export_from_pool(&db).await.unwrap().contains("LOCAL_LINK_SENTINEL"));
  });
}

/// 本机剧诗详情不可读取或链接键不可安全保留时拒绝采用，并回滚前表更新。
/// @since Beta v0.14.2
#[test]
fn adoption_rejects_unreadable_local_lineup_and_rolls_back() {
  tauri::async_runtime::block_on(async {
    let uid = "123456789";
    for detail in [
      None,
      Some("not JSON"),
      Some("[]"),
      Some("{}"),
      Some(r#"{"lineup_link":null}"#),
      Some(r#"{"lineup_link":17}"#),
      Some(r#"{"lineup_link":"a","lineup_link":"b"}"#),
    ] {
      let db = pool().await;
      let initial = snapshot(vec![], vec![abyss(uid, 1)], vec![combat(uid, 1)], vec![]);
      import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
      sqlx::query("UPDATE RoleCombat SET detail=$1").bind(detail).execute(&db).await.unwrap();
      let mut spiral = abyss(uid, 1);
      spiral["totalStar"] = json!(30);
      let incoming = snapshot(vec![], vec![spiral], vec![combat(uid, 1)], vec![]);
      let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
      assert_eq!(
        adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.err().as_deref(),
        Some(UNSUPPORTED_LINEUP)
      );
      assert_eq!(
        sqlx::query_scalar::<_, Option<String>>("SELECT detail FROM RoleCombat")
          .fetch_one(&db)
          .await
          .unwrap()
          .as_deref(),
        detail
      );
      assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT totalStar FROM SpiralAbyss")
          .fetch_one(&db)
          .await
          .unwrap(),
        3
      );
    }
  });
}

/// 采用的固定类型和摘要形状在访问数据库前检查；坏包仍按原版本完整验证。
/// @since Beta v0.14.2
#[test]
fn adoption_validates_selection_and_full_snapshot_before_database_access() {
  tauri::async_runtime::block_on(async {
    let instances = DbInstances::default();
    let valid = snapshot(vec![], vec![abyss("123456789", 1)], vec![], vec![]);
    for digest in ["", "0", &"0".repeat(63), &"0".repeat(65), &"g".repeat(64), &"中".repeat(64)] {
      let expected = BTreeMap::from([(SyncChallengeTable::SpiralAbyss, digest.into())]);
      assert_eq!(
        adopt_sync_snapshot_internal(&instances, &valid, &expected).await.err().as_deref(),
        Some(INVALID)
      );
    }
    assert_eq!(
      adopt_sync_snapshot_internal(&instances, &valid, &BTreeMap::new()).await.err().as_deref(),
      Some(INVALID)
    );
    for table in ["GachaRecords", "Unknown", "spiralAbyss", "RoleCombat;DROP TABLE RoleCombat"] {
      assert!(
        serde_json::from_value::<SyncConflictBaselines>(json!({table: "0".repeat(64)})).is_err()
      );
    }
    let expected: SyncConflictBaselines = serde_json::from_value(json!({
      "SpiralAbyss":"a".repeat(64), "RoleCombat":"b".repeat(64), "HardChallenge":"c".repeat(64)
    }))
    .unwrap();
    assert_eq!(serde_json::to_value(&expected).unwrap().as_object().unwrap().len(), 3);
    let mut future: Value = serde_json::from_str(&valid).unwrap();
    future["version"] = json!(4);
    assert_eq!(
      adopt_sync_snapshot_internal(&instances, &future.to_string(), &expected)
        .await
        .err()
        .as_deref(),
      Some(VERSION_UNSUPPORTED)
    );
    let mut corrupt = combat("123456789", 1);
    corrupt["detail"] = json!("{}");
    let invalid = snapshot(vec![], vec![], vec![corrupt], vec![]);
    assert!(
      adopt_sync_snapshot_internal(&instances, &invalid, &expected)
        .await
        .err()
        .unwrap()
        .starts_with("SYNC_INVALID：RoleCombat.detail")
    );
    assert_eq!(
      adopt_sync_snapshot_internal(&instances, &valid, &expected).await.err().as_deref(),
      Some(STATE)
    );
  });
}

/// 整表默认与逐条例外一起生效；后表基线过期时必须回滚前表更新。
/// @since Beta v0.14.2
#[test]
fn adoption_applies_individual_overrides_in_one_transaction() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let local = snapshot(vec![], vec![abyss(uid, 1), abyss(uid, 2)], vec![combat(uid, 1)], vec![]);
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut first = abyss(uid, 1);
    first["totalStar"] = json!(30);
    let mut second = abyss(uid, 2);
    second["totalStar"] = json!(30);
    let mut theatre = combat(uid, 1);
    theatre["hasData"] = json!(0);
    let rows =
      validate_snapshot(&snapshot(vec![], vec![first, second], vec![theatre], vec![])).unwrap();
    let preview = import_into_pool(&db, &rows).await.unwrap();
    let mut policy = SyncAdoptionPolicy::default();
    policy.bulk_baselines.insert(
      SyncChallengeTable::SpiralAbyss,
      preview.conflict_baselines[&SyncChallengeTable::SpiralAbyss].clone(),
    );
    let mut theatre_key = None;
    for (name, table, id, decision) in [
      ("SpiralAbyss", SyncChallengeTable::SpiralAbyss, "2", SyncAdoptionDecision::KeepLocal),
      ("RoleCombat", SyncChallengeTable::RoleCombat, "1", SyncAdoptionDecision::AdoptSnapshot),
    ] {
      let detail =
        preview.conflict_details.iter().find(|row| row.table == name && row.id == id).unwrap();
      let key = SyncConflictKey { table, uid: uid.into(), id: id.into() };
      if table == SyncChallengeTable::RoleCombat {
        theatre_key = Some(key.clone());
      }
      policy.records.insert(
        key,
        SyncAdoptionRecord { baseline: detail.record_baseline.clone().unwrap(), decision },
      );
    }
    let theatre_key = theatre_key.unwrap();
    let mut stale = policy.clone();
    stale.records.get_mut(&theatre_key).unwrap().baseline = "0".repeat(64);
    let before = export_from_pool(&db).await.unwrap();
    assert_eq!(
      import_into_pool_with_adoption_policy(
        &db,
        &rows,
        Some(&stale),
        MAX_IMPORT_COMPARISON_BYTES,
        Instant::now() + IMPORT_DURATION,
      )
      .await
      .err()
      .as_deref(),
      Some(CONFLICT_STALE),
    );
    assert_eq!(export_from_pool(&db).await.unwrap(), before);
    let result = import_into_pool_with_adoption_policy(
      &db,
      &rows,
      Some(&policy),
      MAX_IMPORT_COMPARISON_BYTES,
      Instant::now() + IMPORT_DURATION,
    )
    .await
    .unwrap();
    assert_eq!(result.spiral_abyss.adopted, 1);
    assert_eq!(result.spiral_abyss.conflicts, 1);
    assert_eq!(result.role_combat.adopted, 1);
    assert_eq!(result.conflict_details.len(), 1);
    assert_eq!(result.conflict_details[0].id, "2");
    assert_ne!(
      result.conflict_baselines[&SyncChallengeTable::SpiralAbyss],
      preview.conflict_baselines[&SyncChallengeTable::SpiralAbyss],
    );
  });
}
/// 后表比较预算耗尽时，已执行的前表采用也必须回滚，不能换成不受限的新通路。
/// @since Beta v0.14.2
#[test]
fn adoption_comparison_budget_rolls_back_pending_updates() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let local =
      validate_snapshot(&snapshot(vec![], vec![abyss(uid, 1)], vec![combat(uid, 1)], vec![]))
        .unwrap();
    import_into_pool(&db, &local).await.unwrap();
    let mut spiral = abyss(uid, 1);
    spiral["totalStar"] = json!(30);
    let mut theatre = combat(uid, 1);
    theatre["hasData"] = json!(0);
    let rows = validate_snapshot(&snapshot(vec![], vec![spiral], vec![theatre], vec![])).unwrap();
    let preview = import_into_pool(&db, &rows).await.unwrap();
    let allowance: usize = local[1][0]
      .values()
      .chain(rows[1][0].values())
      .map(|value| value.as_str().map_or(size_of::<i64>(), str::len))
      .sum();
    let before = export_from_pool(&db).await.unwrap();
    assert_eq!(
      import_into_pool_with_policy(
        &db,
        &rows,
        Some(&preview.conflict_baselines),
        allowance,
        Instant::now() + IMPORT_DURATION
      )
      .await
      .err()
      .as_deref(),
      Some(COMPARISON_LIMIT)
    );
    assert_eq!(export_from_pool(&db).await.unwrap(), before);
  });
}

/// 更新已在 SQLite 中执行但期限届满时，整包回滚且同一池仍可重新采用。
/// @since Beta v0.14.2
#[test]
fn adoption_deadline_rolls_back_pending_update() {
  tauri::async_runtime::block_on(async {
    use std::sync::{
      Arc,
      atomic::{AtomicBool, Ordering},
    };
    let db = pool().await;
    let uid = "123456789";
    let initial = snapshot(vec![], vec![abyss(uid, 1)], vec![], vec![]);
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
    let mut spiral = abyss(uid, 1);
    spiral["totalStar"] = json!(30);
    let rows = validate_snapshot(&snapshot(vec![], vec![spiral], vec![], vec![])).unwrap();
    let preview = import_into_pool(&db, &rows).await.unwrap();
    let observed = Arc::new(AtomicBool::new(false));
    let hook = Arc::clone(&observed);
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut conn = db.acquire().await.unwrap();
    conn.lock_handle().await.unwrap().set_update_hook(move |_| {
      hook.store(true, Ordering::Relaxed);
      std::thread::sleep(
        deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(25),
      );
    });
    drop(conn);
    let result = import_into_pool_with_policy(
      &db,
      &rows,
      Some(&preview.conflict_baselines),
      MAX_IMPORT_COMPARISON_BYTES,
      deadline,
    )
    .await;
    assert!(observed.load(Ordering::Relaxed));
    assert_eq!(result.err().as_deref(), Some(IMPORT_TIMEOUT));
    let mut conn = db.acquire().await.unwrap();
    conn.lock_handle().await.unwrap().remove_update_hook();
    drop(conn);
    assert_eq!(export_from_pool(&db).await.unwrap(), initial);
    let retry = import_into_pool_with_policy(
      &db,
      &rows,
      Some(&preview.conflict_baselines),
      MAX_IMPORT_COMPARISON_BYTES,
      Instant::now() + IMPORT_DURATION,
    )
    .await
    .unwrap();
    assert_eq!(retry.spiral_abyss.adopted, 1);
  });
}

/// 表级 REPLACE 冲突策略不得删除另一行，后表更新失败必须回滚前表采用。
/// @since Beta v0.14.2
#[test]
fn adoption_constraint_failure_aborts_without_replace_or_partial_commit() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    sqlx::raw_sql(
      "DROP TABLE HardChallenge; CREATE TABLE HardChallenge (
        uid TEXT, id INTEGER, startTime TEXT, endTime TEXT, name TEXT UNIQUE ON CONFLICT REPLACE,
        single TEXT, mp TEXT, blings TEXT, updated TEXT, PRIMARY KEY(uid, id));",
    )
    .execute(&db)
    .await
    .unwrap();
    let uid = "123456789";
    let initial = snapshot(
      vec![],
      vec![abyss(uid, 1)],
      vec![],
      vec![challenge(uid, 1, "待改"), challenge(uid, 2, "已有")],
    );
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
    let mut spiral = abyss(uid, 1);
    spiral["totalStar"] = json!(30);
    let incoming = snapshot(vec![], vec![spiral], vec![], vec![challenge(uid, 1, "已有")]);
    let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
    assert_eq!(
      adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.err().as_deref(),
      Some(DATABASE)
    );
    assert_eq!(export_from_pool(&db).await.unwrap(), initial);
  });
}

/// 不插缺的采用无需扩展列默认值，仍保留既有的必填扩展数据。
/// @since Beta v0.14.2
#[test]
fn adoption_preserves_required_extension_without_insert_default() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let initial = snapshot(vec![], vec![], vec![], vec![challenge(uid, 1, "本机")]);
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
    let incoming = snapshot(vec![], vec![], vec![], vec![challenge(uid, 1, "远端")]);
    let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
    sqlx::raw_sql(
      "ALTER TABLE HardChallenge RENAME TO PreviousHardChallenge;
        CREATE TABLE HardChallenge (uid TEXT, id INTEGER, startTime TEXT, endTime TEXT,
          name TEXT, single TEXT, mp TEXT, blings TEXT, updated TEXT,
          private_note TEXT NOT NULL, PRIMARY KEY(uid, id));
        INSERT INTO HardChallenge SELECT uid,id,startTime,endTime,name,single,mp,blings,updated,
          'REQUIRED_LOCAL_SENTINEL' FROM PreviousHardChallenge;
        DROP TABLE PreviousHardChallenge;",
    )
    .execute(&db)
    .await
    .unwrap();
    let result = adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await.unwrap();
    assert_eq!(result.hard_challenge.adopted, 1);
    assert_eq!(
      sqlx::query_scalar::<_, String>("SELECT private_note FROM HardChallenge")
        .fetch_one(&db)
        .await
        .unwrap(),
      "REQUIRED_LOCAL_SENTINEL"
    );
  });
}

/// 同 ID 的祈愿只报告业务差异，ID 不经过浮点转换，重拉仍保留原记录。
/// @since Beta v0.14.2
#[test]
fn wish_conflict_explains_the_exact_name_difference_without_writing() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let id = "899999999999990001";
    let uid = "999000101";
    let local = snapshot(vec![gacha(id, uid, "冷刃")], vec![], vec![], vec![]);
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut wish = gacha(id, uid, "无锋剑");
    // 数据刷新时间不同不构成冲突，也不应写进解释。
    wish["updated"] = json!("2026-01-03 03:04:05");
    let incoming = snapshot(vec![wish], vec![], vec![], vec![]);
    let records = validate_snapshot(&incoming).unwrap();
    for _ in 0..2 {
      let result = serde_json::to_value(import_into_pool(&db, &records).await.unwrap()).unwrap();
      assert_eq!(
        result["gachaRecords"],
        json!({"inserted":0,"identical":0,"conflicts":1,"adopted":0})
      );
      assert_eq!(result["omittedConflicts"], json!(0));
      assert_eq!(
        result["conflictDetails"],
        json!([{
          "table":"GachaRecords","uid":uid,"id":id,"time":"2026-01-02 03:04:05","endTime":null,
          "recordBaseline":null,
          "changes":[{"field":"name","values":{"local":"冷刃","snapshot":"无锋剑"}}]
        }])
      );
      assert_eq!(export_from_pool(&db).await.unwrap(), local);
    }
  });
}

/// 同键的敏感旧值、未知本机列和 JSON 键都不会进入 IPC 明细。
/// @since Beta v0.14.2
#[test]
fn conflict_details_do_not_echo_untrusted_values_or_nested_json() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let initial = snapshot(vec![gacha("100", uid, "冷刃")], vec![], vec![combat(uid, 1)], vec![]);
    let valid = validate_snapshot(&initial).unwrap();
    import_into_pool(&db, &valid).await.unwrap();
    sqlx::query("ALTER TABLE GachaRecords ADD COLUMN private_column TEXT")
      .execute(&db)
      .await
      .unwrap();
    sqlx::query("UPDATE GachaRecords SET name=$1, private_column=$2")
      .bind("https://example.invalid/secret?token=NAME_SENTINEL")
      .bind("COLUMN_SENTINEL")
      .execute(&db)
      .await
      .unwrap();
    let mut detail = parse_nested(&valid[2][0]["detail"]).unwrap();
    detail["lineup_link"] = json!("https://example.invalid/LINEUP_SENTINEL");
    detail["NESTED_KEY_SENTINEL"] = json!("NESTED_VALUE_SENTINEL");
    sqlx::query("UPDATE RoleCombat SET detail=$1")
      .bind(detail.to_string())
      .execute(&db)
      .await
      .unwrap();
    let result = serde_json::to_value(import_into_pool(&db, &valid).await.unwrap()).unwrap();
    let serialized = result.to_string();
    for forbidden in ["SENTINEL", "https://", "private_column", "rounds_data", "lineup_link"] {
      assert!(!serialized.contains(forbidden));
    }
    assert_eq!(result["gachaRecords"]["conflicts"], json!(1));
    assert_eq!(result["roleCombat"]["conflicts"], json!(1));
    assert_eq!(result["conflictDetails"][0]["changes"], json!([{"field":"name"}]));
    assert!(result["conflictDetails"][0]["recordBaseline"].is_null());
    let baseline = result["conflictDetails"][1]["recordBaseline"].as_str().unwrap();
    assert_eq!(baseline.len(), 64);
    assert!(baseline.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(
      result["conflictDetails"][1],
      json!({
        "table":"RoleCombat","uid":uid,"id":"1","time":"2026-01-02 03:04:05",
        "endTime":"2026-01-02 03:04:05","recordBaseline":baseline,"changes":[{"field":"detail"}]
      })
    );
  });
}

/// 明细全局限额独立于真实计数，超额的其他类别仍会计数。
/// @since Beta v0.14.2
#[test]
fn conflict_details_are_bounded_but_counts_remain_exact() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let wishes = |name: &str| {
      (1..=MAX_CONFLICT_DETAILS + 1).map(|id| gacha(&format!("{id:03}"), uid, name)).collect()
    };
    let local = snapshot(wishes("冷刃"), vec![], vec![combat(uid, 1)], vec![]);
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    let mut period = combat(uid, 1);
    period["hasData"] = json!(0);
    let incoming = snapshot(wishes("无锋剑"), vec![], vec![period], vec![]);
    let valid = validate_snapshot(&incoming).unwrap();
    let result = import_into_pool(&db, &valid).await.unwrap();
    assert_eq!(result.gacha_records.conflicts, (MAX_CONFLICT_DETAILS + 1) as u64);
    assert_eq!(result.role_combat.conflicts, 1);
    assert_eq!(result.conflict_details.len(), MAX_CONFLICT_DETAILS);
    assert_eq!(result.omitted_conflicts, 2);
    assert!(result.conflict_details.iter().any(|detail| detail.table == "RoleCombat"));
    assert_eq!(export_from_pool(&db).await.unwrap(), local);
  });
}

/// 两条各自合法的同键战绩共用比对预算；超过总量时回滚先插入的祈愿。
/// @since Beta v0.14.2
#[test]
fn import_budget_counts_matching_json_across_tables_and_rolls_back() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let uid = "123456789";
    let abyss = abyss(uid, 1);
    let combat = combat(uid, 1);
    let stored = snapshot(vec![], vec![abyss.clone()], vec![combat.clone()], vec![]);
    import_into_pool(&db, &validate_snapshot(&stored).unwrap()).await.unwrap();

    let padding = " ".repeat(8 * 1024);
    sqlx::query("UPDATE main.SpiralAbyss SET floors = floors || $1")
      .bind(&padding)
      .execute(&db)
      .await
      .unwrap();
    sqlx::query("UPDATE main.RoleCombat SET detail = detail || $1")
      .bind(&padding)
      .execute(&db)
      .await
      .unwrap();
    let baseline = export_from_pool(&db).await.unwrap();
    let limit = 2 * padding.len() - 1;
    for (abyss, combat) in [(vec![abyss.clone()], vec![]), (vec![], vec![combat.clone()])] {
      let wire = snapshot(vec![], abyss, combat, vec![]);
      let rows = validate_snapshot(&wire).unwrap();
      let stats =
        import_into_pool_with_limits(&db, &rows, limit, Instant::now() + Duration::from_secs(10))
          .await
          .unwrap();
      assert_eq!(stats.spiral_abyss.identical + stats.role_combat.identical, 1);
    }

    let incoming = snapshot(vec![gacha("100", uid, "测试")], vec![abyss], vec![combat], vec![]);
    let rows = validate_snapshot(&incoming).unwrap();
    let error =
      import_into_pool_with_limits(&db, &rows, limit, Instant::now() + Duration::from_secs(10))
        .await
        .err();
    assert_eq!(error.as_deref(), Some(COMPARISON_LIMIT));
    assert_eq!(export_from_pool(&db).await.unwrap(), baseline);
  });
}

/// 在 SQLite 已执行插入但尚未提交时到期；同一连接读回没有提交的记录。
/// @since Beta v0.14.2
#[test]
fn import_budget_deadline_rolls_back_pending_insert() {
  tauri::async_runtime::block_on(async {
    use std::sync::{
      Arc,
      atomic::{AtomicBool, Ordering},
    };

    let db = pool().await;
    let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    let rows = validate_snapshot(&input).unwrap();
    let mut conn = db.acquire().await.unwrap();
    let observed = Arc::new(AtomicBool::new(false));
    let in_worker = Arc::clone(&observed);
    let deadline = Instant::now() + Duration::from_secs(1);
    conn.lock_handle().await.unwrap().set_update_hook(move |_| {
      in_worker.store(true, Ordering::Relaxed);
      std::thread::sleep(
        deadline.saturating_duration_since(Instant::now()) + Duration::from_millis(25),
      );
    });
    drop(conn);
    let error = import_into_pool_with_limits(&db, &rows, usize::MAX, deadline).await.err();
    assert!(observed.load(Ordering::Relaxed));
    assert_eq!(error.as_deref(), Some(IMPORT_TIMEOUT));
    let mut conn = db.acquire().await.unwrap();
    conn.lock_handle().await.unwrap().remove_update_hook();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords")
      .fetch_one(&mut *conn)
      .await
      .unwrap();
    assert_eq!(count, 0);
    drop(conn);
    assert_eq!(import_into_pool(&db, &rows).await.unwrap().gacha_records.inserted, 1);
  });
}

/// 写入已完成，提交等待另一连接释放读锁；释放时已过期限，不能提交整包。
/// @since Beta v0.14.2
#[test]
fn import_budget_deadline_prevents_commit_after_lock_wait() {
  tauri::async_runtime::block_on(async {
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};

    let scratch = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
      .filename(scratch.path().join("import.sqlite"))
      .create_if_missing(true)
      .journal_mode(SqliteJournalMode::Delete);
    let db = SqlitePoolOptions::new().max_connections(2).connect_with(options).await.unwrap();
    sqlx::raw_sql(include_str!("../../../src/plugins/Sqlite/sql/createTable.sql"))
      .execute(&db)
      .await
      .unwrap();

    let count_sql = "SELECT COUNT(*) FROM main.GachaRecords";
    let mut reader = db.begin().await.unwrap();
    assert_eq!(sqlx::query_scalar::<_, i64>(count_sql).fetch_one(&mut *reader).await.unwrap(), 0);
    let mut writer = db.acquire().await.unwrap();
    let (inserted, observed) = tokio::sync::oneshot::channel();
    let mut inserted = Some(inserted);
    writer.lock_handle().await.unwrap().set_update_hook(move |_| {
      if let Some(inserted) = inserted.take() {
        let _ = inserted.send(());
      }
    });
    drop(writer);

    let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    let rows = validate_snapshot(&input).unwrap();
    let deadline = Instant::now() + Duration::from_secs(1);
    let (result, ()) =
      tokio::join!(import_into_pool_with_limits(&db, &rows, usize::MAX, deadline), async {
        tokio::time::timeout_at(deadline, observed).await.unwrap().unwrap();
        tokio::time::sleep_until(deadline + Duration::from_millis(100)).await;
        reader.rollback().await.unwrap();
      });
    assert_eq!(result.err().as_deref(), Some(IMPORT_TIMEOUT));
    assert_eq!(sqlx::query_scalar::<_, i64>(count_sql).fetch_one(&db).await.unwrap(), 0);
    // 显式 BEGIN 不允许嵌套，核对池中两条连接都没有过期的事务状态。
    let mut first = db.acquire().await.unwrap();
    let mut second = db.acquire().await.unwrap();
    for conn in [&mut first, &mut second] {
      conn.begin_with("BEGIN").await.unwrap().rollback().await.unwrap();
    }
    drop((first, second));
    assert_eq!(import_into_pool(&db, &rows).await.unwrap().gacha_records.inserted, 1);
    db.close().await;
  });
}

/// 构造跨日的完整危战期次，供同键比较用例共用。
/// @since Beta v0.14.2
fn challenge_period(start: &str, end: &str) -> Value {
  let mut row = challenge("123456789", 42, "一期");
  row["startTime"] = json!(start);
  row["endTime"] = json!(end);
  row
}

/// 同一绝对区间以不同时区的本地时间写入，双向比较不应冲突或改写。
/// @since Beta v0.14.2
#[test]
fn challenge_period_wall_clock_shift_is_identical_without_rewriting() {
  tauri::async_runtime::block_on(async {
    let shanghai = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
    for local in [
      challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00"),
      challenge_period("2026-01-02 04:45:00", "2026-01-16 04:45:00"),
    ] {
      for (stored, incoming) in [(&local, &shanghai), (&shanghai, &local)] {
        let db = pool().await;
        seed_legacy_local(&db, &TABLES[3], stored).await;
        let original = export_from_pool(&db).await.unwrap();
        let wire = snapshot(vec![], vec![], vec![], vec![incoming.clone()]);
        let rows = validate_snapshot(&wire).unwrap();
        let result = import_into_pool(&db, &rows).await.unwrap();
        let stats = &result.hard_challenge;
        assert_eq!(
          (stats.inserted, stats.identical, stats.conflicts),
          (0, 1, 0),
          "{} vs {}",
          stored["startTime"],
          incoming["startTime"],
        );
        assert!(result.conflict_details.is_empty());
        assert_legacy_retained(&db, &TABLES[3], stored).await;
        assert_eq!(export_from_pool(&db).await.unwrap(), original);
      }
    }
  });
}

/// 发布去重与拉取比较共用数字、旧空值、外链和危战期次等价规则，真实键或成绩变化仍不等价。
/// @since Beta v0.14.2
#[test]
fn fingerprints_follow_business_equivalence_without_merging_keys_or_scores() {
  let mut numeric = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
  let mut numeric_single = parse_nested(&numeric["single"]).unwrap();
  numeric_single["best"]["second"] = json!(12.0);
  numeric["single"] = json!(numeric_single.to_string());
  let base = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
  let shifted = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
  let base_fingerprint =
    validate_snapshot_fingerprint(&snapshot(vec![], vec![], vec![], vec![base])).unwrap();
  assert!(base_fingerprint.matches(
    &validate_snapshot_fingerprint(&snapshot(vec![], vec![], vec![], vec![numeric])).unwrap()
  ));
  assert!(base_fingerprint.matches(
    &validate_snapshot_fingerprint(&snapshot(vec![], vec![], vec![], vec![shifted])).unwrap()
  ));

  let mut score_changed = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
  let mut changed_single = parse_nested(&score_changed["single"]).unwrap();
  changed_single["best"]["second"] = json!(13);
  score_changed["single"] = json!(changed_single.to_string());
  assert!(!base_fingerprint.matches(
    &validate_snapshot_fingerprint(&snapshot(vec![], vec![], vec![], vec![score_changed])).unwrap()
  ));

  let mut different_key = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
  different_key["id"] = json!(43);
  assert!(!base_fingerprint.matches(
    &validate_snapshot_fingerprint(&snapshot(vec![], vec![], vec![], vec![different_key])).unwrap()
  ));

  let wishes = vec![gacha("100", "123456789", "无锋剑"), gacha("200", "123456789", "无锋剑")];
  let mut reordered = wishes.clone();
  reordered.reverse();
  reordered[0]["updated"] = json!("2026-02-01 12:00:00");
  assert!(
    validate_snapshot_fingerprint(&snapshot(wishes, vec![], vec![], vec![])).unwrap().matches(
      &validate_snapshot_fingerprint(&snapshot(reordered, vec![], vec![], vec![])).unwrap()
    )
  );

  let missing_name = snapshot(vec![gacha("100", "123456789", "")], vec![], vec![], vec![]);
  let legacy_name = snapshot(vec![gacha("100", "123456789", "undefined")], vec![], vec![], vec![]);
  assert!(
    validate_snapshot_fingerprint(&missing_name)
      .unwrap()
      .matches(&validate_snapshot_fingerprint(&legacy_name).unwrap())
  );

  let mut empty_skip = abyss("123456789", 1);
  empty_skip["skippedFloor"] = json!("");
  let null_skip = snapshot(vec![], vec![abyss("123456789", 1)], vec![], vec![]);
  let empty_skip = snapshot(vec![], vec![empty_skip], vec![], vec![]);
  assert!(
    validate_snapshot_fingerprint(&null_skip)
      .unwrap()
      .matches(&validate_snapshot_fingerprint(&empty_skip).unwrap())
  );

  let mut external = combat("123456789", 1);
  let mut external_detail = parse_nested(&external["detail"]).unwrap();
  external_detail["lineup_link"] = json!("https://example.invalid/private");
  external["detail"] = json!(external_detail.to_string());
  normalize_export_record(&TABLES[2], external.as_object_mut().unwrap()).unwrap();
  assert!(
    validate_snapshot_fingerprint(&snapshot(vec![], vec![], vec![external], vec![]))
      .unwrap()
      .matches(
        &validate_snapshot_fingerprint(&snapshot(
          vec![],
          vec![],
          vec![combat("123456789", 1)],
          vec![],
        ))
        .unwrap()
      )
  );
}

/// 不同长度、不可信的平移和真实战绩差异仍报冲突。
/// @since Beta v0.14.2
#[test]
fn challenge_period_keeps_real_differences_and_other_tables_strict() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let local = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
    seed_legacy_local(&db, &TABLES[3], &local).await;
    let shifted = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
    let mut score_changed = shifted.clone();
    let mut single = parse_nested(&score_changed["single"]).unwrap();
    single["best"]["second"] = json!(13);
    score_changed["single"] = json!(single.to_string());
    for (incoming, expected_field) in [
      (challenge_period("2026-01-02 07:00:00", "2026-01-16 08:00:00"), "endTime"),
      (challenge_period("2026-01-01 15:00:00", "2026-01-15 16:00:00"), "startTime"),
      (challenge_period("2026-01-02 06:59:00", "2026-01-16 06:59:00"), "startTime"),
      (challenge_period("2026-01-01 04:45:00", "2026-01-15 04:45:00"), "startTime"),
      (score_changed, "single"),
    ] {
      let wire = snapshot(vec![], vec![], vec![], vec![incoming]);
      let result = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
      assert_eq!((result.hard_challenge.conflicts, result.hard_challenge.identical), (1, 0));
      assert!(
        result.conflict_details[0].changes.iter().any(|change| change.field == expected_field)
      );
    }
    assert_legacy_retained(&db, &TABLES[3], &local).await;

    let mut theater = combat("123456789", 42);
    for field in ["startTime", "endTime"] {
      theater[field] = local[field].clone();
    }
    seed_legacy_local(&db, &TABLES[2], &theater).await;
    for field in ["startTime", "endTime"] {
      theater[field] = shifted[field].clone();
    }
    let wire = snapshot(vec![], vec![], vec![theater], vec![]);
    let result = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
    assert_eq!((result.role_combat.conflicts, result.role_combat.identical), (1, 0));
  });
}

/// 明细已满时，不能将期次起止排在前面误当作没有其他业务差异。
/// @since Beta v0.14.2
#[test]
fn challenge_period_keeps_real_counts_after_conflict_detail_limit() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let wishes = |name: &str| {
      (1..=MAX_CONFLICT_DETAILS).map(|id| gacha(&format!("{id:03}"), "123456789", name)).collect()
    };
    let local = challenge_period("2026-01-02 07:00:00", "2026-01-16 07:00:00");
    let mut next = local.clone();
    next["id"] = json!(43);
    let initial = snapshot(wishes("冷刃"), vec![], vec![], vec![local, next]);
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();

    let shifted = challenge_period("2026-01-01 15:00:00", "2026-01-15 15:00:00");
    let mut changed = shifted.clone();
    changed["id"] = json!(43);
    changed["name"] = json!("更新期次");
    let wire = snapshot(wishes("无锋剑"), vec![], vec![], vec![shifted, changed]);
    let result = import_into_pool(&db, &validate_snapshot(&wire).unwrap()).await.unwrap();
    assert_eq!(result.conflict_details.len(), MAX_CONFLICT_DETAILS);
    assert_eq!((result.hard_challenge.identical, result.hard_challenge.conflicts), (1, 1));
    assert_eq!(result.omitted_conflicts, 1);
    assert_eq!(export_from_pool(&db).await.unwrap(), initial);
  });
}

/// 全局祈愿 id 不因 UID 不同而覆盖；复合键允许相同 id 的不同 UID。
/// @since Beta v0.14.2
#[test]
fn keys_conflicts_and_uid_isolation() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let initial = snapshot(
      vec![gacha("100", "111111111", "原值")],
      vec![abyss("111111111", 1)],
      vec![],
      vec![],
    );
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
    let incoming = snapshot(
      vec![gacha("100", "222222222", "不同值"), gacha("101", "222222222", "新增")],
      vec![abyss("222222222", 1)],
      vec![],
      vec![],
    );
    let result = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
    assert_eq!(result.gacha_records.conflicts, 1);
    assert_eq!(result.gacha_records.inserted, 1);
    assert_eq!(result.spiral_abyss.inserted, 1);
    let report = serde_json::to_value(result).unwrap();
    assert_eq!(report["conflictDetails"][0]["uid"], json!("222222222"));
    assert_eq!(
      report["conflictDetails"][0]["changes"],
      json!([
        {"field":"uid","values":{"local":"111111111","snapshot":"222222222"}},
        {"field":"name"}
      ])
    );
    let original: (String, String) =
      sqlx::query_as("SELECT uid, name FROM GachaRecords WHERE id = '100'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(original, ("111111111".to_string(), "原值".to_string()));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM SpiralAbyss WHERE id = 1")
      .fetch_one(&db)
      .await
      .unwrap();
    assert_eq!(count, 2);
    let omissions = snapshot(vec![gacha("101", "222222222", "新增")], vec![], vec![], vec![]);
    import_into_pool(&db, &validate_snapshot(&omissions).unwrap()).await.unwrap();
    let gacha_count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
    let abyss_count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.SpiralAbyss").fetch_one(&db).await.unwrap();
    assert_eq!(gacha_count, 2);
    assert_eq!(abyss_count, 2);
  });
}

/// 即使后表插入受约束失败，前表插入也必须回滚。
/// @since Beta v0.14.2
#[test]
fn database_failure_rolls_back_every_table() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    sqlx::raw_sql(
      "DROP TABLE main.HardChallenge;
        CREATE TABLE main.HardChallenge (
          uid TEXT, id INTEGER, startTime TEXT, endTime TEXT,
          name TEXT UNIQUE ON CONFLICT REPLACE, single TEXT, mp TEXT, blings TEXT, updated TEXT,
          PRIMARY KEY(uid, id)
        );",
    )
    .execute(&db)
    .await
    .unwrap();
    let initial = snapshot(vec![], vec![], vec![], vec![challenge("111111111", 1, "相同名称")]);
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();
    let incoming = snapshot(
      vec![gacha("101", "111111111", "新增")],
      vec![],
      vec![],
      vec![challenge("222222222", 2, "相同名称")],
    );
    assert_eq!(
      import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.err().unwrap(),
      DATABASE
    );
    let count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
    assert_eq!(count, 0);
    let originals: Vec<(String, i64, String)> =
      sqlx::query_as("SELECT uid, id, name FROM main.HardChallenge").fetch_all(&db).await.unwrap();
    assert_eq!(originals, vec![("111111111".to_string(), 1, "相同名称".to_string())]);
  });
}

/// 危战追加列按列名读写；祈愿缺值用旧版能导出的本机表示，不补造数据。
/// @since Beta v0.14.2
#[test]
fn migrated_column_order_and_legacy_nulls_are_handled_without_fabrication() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    sqlx::raw_sql(
      "DROP TABLE main.HardChallenge;
        CREATE TABLE main.HardChallenge (
          id INTEGER, uid TEXT, name TEXT, startTime TEXT, endTime TEXT, updated TEXT,
          PRIMARY KEY(uid, id)
        );
        ALTER TABLE main.HardChallenge ADD single TEXT;
        ALTER TABLE main.HardChallenge ADD mp TEXT;
        ALTER TABLE main.HardChallenge ADD blings TEXT;",
    )
    .execute(&db)
    .await
    .unwrap();
    let mut historical = gacha("100", "123456789", "曾用物品");
    for key in ["itemId", "type", "rank"] {
      historical[key] = Value::Null;
    }
    let input =
      snapshot(vec![historical.clone()], vec![], vec![], vec![challenge("123456789", 1, "一期")]);
    let result = import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
    assert_eq!(result.gacha_records.inserted, 1);
    assert_eq!(result.hard_challenge.inserted, 1);
    let stored: (Option<String>, Option<String>, Option<String>) =
      sqlx::query_as("SELECT itemId, type, rank FROM main.GachaRecords")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(stored, (Some(String::new()), Some("null".into()), Some("null".into())));
    assert_eq!(export_from_pool(&db).await.unwrap(), input);

    historical["itemId"] = json!("10001");
    historical["type"] = json!("武器");
    historical["rank"] = json!("3");
    let changed = validate_snapshot(&snapshot(vec![historical], vec![], vec![], vec![])).unwrap();
    let conflict = serde_json::to_value(import_into_pool(&db, &changed).await.unwrap()).unwrap();
    assert_eq!(conflict["gachaRecords"]["conflicts"], json!(1));
    assert_eq!(
      conflict["conflictDetails"][0]["changes"],
      json!([
        {"field":"itemId","values":{"local":null,"snapshot":"10001"}},
        {"field":"type","values":{"local":null,"snapshot":"武器"}},
        {"field":"rank","values":{"local":null,"snapshot":"3"}}
      ])
    );
    assert_eq!(export_from_pool(&db).await.unwrap(), input);

    sqlx::query("UPDATE main.HardChallenge SET single = NULL WHERE id = 1")
      .execute(&db)
      .await
      .unwrap();
    assert_eq!(export_from_pool(&db).await.err().unwrap(), LEGACY_CHALLENGE);
    // 目标库中的旧行按主键保留，不拿源端数据去补齐。
    let stats = import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
    assert_eq!((stats.gacha_records.inserted, stats.gacha_records.identical), (0, 1));
    assert_eq!(stats.gacha_records.conflicts, 0);
    assert_eq!(stats.hard_challenge.conflicts, 1);
    let single: Option<String> =
      sqlx::query_scalar("SELECT single FROM main.HardChallenge WHERE id = 1")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(single.is_none());
  });
}

/// 忽略更新时间、JSON 格式和数字记法，保留原始值并识别真实业务变化。
/// @since Beta v0.14.2
#[test]
fn business_equality_is_semantic_but_array_order_matters() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let wish = gacha("100", "123456789", "测试");
    let abyss_row = abyss("123456789", 1);
    let combat_row = combat("123456789", 1);
    let challenge_row = challenge("123456789", 1, "一期");
    let initial = snapshot(
      vec![wish.clone()],
      vec![abyss_row.clone()],
      vec![combat_row.clone()],
      vec![challenge_row.clone()],
    );
    import_into_pool(&db, &validate_snapshot(&initial).unwrap()).await.unwrap();

    let [mut wish, mut abyss_row, mut combat_row, mut challenge_row] =
      [wish, abyss_row, combat_row, challenge_row];
    for row in [&mut wish, &mut abyss_row, &mut combat_row, &mut challenge_row] {
      row["updated"] = json!("2026-02-02 03:04:05");
    }
    abyss_row["revealRank"] = json!(r#"[ { "value": 1.2e1, "star": 5.0, "id": 10001 } ]"#);
    combat_row["stat"] = json!(serde_json::to_string_pretty(&stat()).unwrap());
    challenge_row["mp"] = json!(r#" { "has_data":false, "challenge": [], "best":null } "#);
    let same = snapshot(vec![wish], vec![abyss_row], vec![combat_row], vec![challenge_row.clone()]);
    let stats = import_into_pool(&db, &validate_snapshot(&same).unwrap()).await.unwrap();
    assert_eq!(stats.gacha_records.identical, 1);
    assert_eq!(stats.spiral_abyss.identical, 1);
    assert_eq!(stats.role_combat.identical, 1);
    assert_eq!(stats.hard_challenge.identical, 1);
    assert!(stats.conflict_details.is_empty());
    assert_eq!(export_from_pool(&db).await.unwrap(), initial);

    let mut details = parse_nested(&challenge_row["single"]).unwrap();
    details["challenge"][0]["monster"]["desc"].as_array_mut().unwrap().reverse();
    challenge_row["single"] = json!(details.to_string());
    let changed = snapshot(vec![], vec![], vec![], vec![challenge_row]);
    let stats = import_into_pool(&db, &validate_snapshot(&changed).unwrap()).await.unwrap();
    assert_eq!(stats.hard_challenge.conflicts, 1);
    let result = serde_json::to_value(stats).unwrap();
    assert_eq!(result["conflictDetails"][0]["changes"], json!([{"field":"single"}]));
    assert_eq!(export_from_pool(&db).await.unwrap(), initial);
  });
}

/// 空库不发布；未证实的列重命名既不读取其值，也不产生部分导入。
/// @since Beta v0.14.2
#[test]
fn empty_export_and_unrecognized_rename_fail_closed() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    assert_eq!(export_from_pool(&db).await.unwrap_err(), EMPTY);
    sqlx::query("ALTER TABLE main.SpiralAbyss RENAME COLUMN skippedFloor TO localRenamedField")
      .execute(&db)
      .await
      .unwrap();
    let incoming = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    let error = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
    assert!(error.starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor"));
    assert!(!error.contains("localRenamedField"));
    assert!(
      export_from_pool(&db).await.unwrap_err().starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor")
    );
    let count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
    assert_eq!(count, 0);
  });
}

/// 源端的任意本地扩展值不得进入快照；目标端默认列及已存在的扩展值不被覆盖。
/// @since Beta v0.14.2
#[test]
fn additive_columns_use_local_defaults_and_do_not_leak_or_overwrite() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let original = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    let records = validate_snapshot(&original).unwrap();
    import_into_pool(&source, &records).await.unwrap();
    sqlx::raw_sql("ALTER TABLE main.GachaRecords ADD COLUMN sourceOnly TEXT;")
      .execute(&source)
      .await
      .unwrap();
    // 本地列超过单字段上限也不应影响快照大小或内容。
    sqlx::query("UPDATE main.GachaRecords SET sourceOnly = $1")
      .bind("x".repeat(MAX_FIELD_BYTES + 1))
      .execute(&source)
      .await
      .unwrap();
    assert_eq!(export_from_pool(&source).await.unwrap(), original);
    assert_eq!(
      sqlx::query_scalar::<_, i64>("SELECT length(sourceOnly) FROM main.GachaRecords")
        .fetch_one(&source)
        .await
        .unwrap(),
      (MAX_FIELD_BYTES + 1) as i64
    );

    sqlx::raw_sql(
      "ALTER TABLE main.GachaRecords ADD COLUMN localNote TEXT;
        ALTER TABLE main.GachaRecords ADD COLUMN localOrigin TEXT NOT NULL DEFAULT 'target-only';",
    )
    .execute(&target)
    .await
    .unwrap();
    let imported = import_into_pool(&target, &records).await.unwrap();
    assert_eq!(imported.gacha_records.inserted, 1);
    let values = || {
      sqlx::query_as::<_, (Option<String>, String)>(
        "SELECT localNote, localOrigin FROM main.GachaRecords",
      )
    };
    assert_eq!(values().fetch_one(&target).await.unwrap(), (None, "target-only".into()));
    sqlx::query("UPDATE main.GachaRecords SET localNote = $1, localOrigin = $2")
      .bind("local note")
      .bind("local origin")
      .execute(&target)
      .await
      .unwrap();
    let repeated = import_into_pool(&target, &records).await.unwrap();
    assert_eq!(repeated.gacha_records.identical, 1);
    assert_eq!(repeated.gacha_records.conflicts, 0);
    assert_eq!(
      values().fetch_one(&target).await.unwrap(),
      (Some("local note".into()), "local origin".into())
    );
    assert_eq!(export_from_pool(&target).await.unwrap(), original);
  });
}

/// 缺少历史可选列的深渊表可双向同步无值记录；有跳层值时旧库必须拒绝整包。
/// @since Beta v0.14.2
#[test]
fn legacy_abyss_projection_never_discards_skipped_floor() {
  tauri::async_runtime::block_on(async {
    let old = pool().await;
    sqlx::query("ALTER TABLE main.SpiralAbyss DROP COLUMN skippedFloor")
      .execute(&old)
      .await
      .unwrap();
    let mut row = abyss("123456789", 1);
    row["skippedFloor"] = json!("");
    let empty = snapshot(vec![], vec![row.clone()], vec![], vec![]);
    let records = validate_snapshot(&empty).unwrap();
    assert_eq!(import_into_pool(&old, &records).await.unwrap().spiral_abyss.inserted, 1);
    assert_eq!(import_into_pool(&old, &records).await.unwrap().spiral_abyss.identical, 1);
    row["skippedFloor"] = Value::Null;
    let normalized = snapshot(vec![], vec![row.clone()], vec![], vec![]);
    assert_eq!(export_from_pool(&old).await.unwrap(), normalized);
    let new = pool().await;
    assert_eq!(
      import_into_pool(&new, &validate_snapshot(&normalized).unwrap())
        .await
        .unwrap()
        .spiral_abyss
        .inserted,
      1
    );
    assert_eq!(export_from_pool(&new).await.unwrap(), normalized);
    let columns: i64 = sqlx::query_scalar(
      "SELECT count(*) FROM pragma_table_info('SpiralAbyss', 'main') WHERE name='skippedFloor'",
    )
    .fetch_one(&old)
    .await
    .unwrap();
    assert_eq!(columns, 0);

    row["skippedFloor"] = json!("09-10");
    let incoming = snapshot(vec![gacha("100", "123456789", "测试")], vec![row], vec![], vec![]);
    let error = import_into_pool(&old, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
    assert!(error.starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor"));
    assert_eq!(
      sqlx::query_scalar::<_, i64>("SELECT count(*) FROM main.GachaRecords")
        .fetch_one(&old)
        .await
        .unwrap(),
      0
    );
    assert_eq!(export_from_pool(&old).await.unwrap(), normalized);
  });
}

/// 新增必填列只能由非空默认值填充；调整已知列的空值约束也不能凭空补值。
/// @since Beta v0.14.2
#[test]
fn incompatible_required_columns_reject_the_entire_import() {
  tauri::async_runtime::block_on(async {
    let database = pool().await;
    sqlx::raw_sql(
      "DROP TABLE main.HardChallenge;
        CREATE TABLE main.HardChallenge (
          uid TEXT, id INTEGER, startTime TEXT, endTime TEXT, name TEXT,
          single TEXT, mp TEXT, blings TEXT, updated TEXT,
          privateRequired TEXT NOT NULL DEFAULT (NULL), PRIMARY KEY(uid, id)
        );",
    )
    .execute(&database)
    .await
    .unwrap();
    let incoming = snapshot(
      vec![gacha("100", "123456789", "测试")],
      vec![],
      vec![],
      vec![challenge("123456789", 1, "一期")],
    );
    let error =
      import_into_pool(&database, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
    assert!(error.starts_with("SYNC_SCHEMA：HardChallenge"));
    assert!(error.contains("没有可用的默认值"));
    assert!(!error.contains("privateRequired"));
    assert_eq!(
      sqlx::query_scalar::<_, i64>("SELECT count(*) FROM main.GachaRecords")
        .fetch_one(&database)
        .await
        .unwrap(),
      0
    );

    let database = pool().await;
    sqlx::query("ALTER TABLE main.SpiralAbyss DROP COLUMN skippedFloor")
      .execute(&database)
      .await
      .unwrap();
    sqlx::query("ALTER TABLE main.SpiralAbyss ADD COLUMN skippedFloor TEXT NOT NULL DEFAULT ''")
      .execute(&database)
      .await
      .unwrap();
    let incoming = snapshot(
      vec![gacha("101", "123456789", "测试")],
      vec![abyss("123456789", 1)],
      vec![],
      vec![],
    );
    let error =
      import_into_pool(&database, &validate_snapshot(&incoming).unwrap()).await.err().unwrap();
    assert!(error.starts_with("SYNC_SCHEMA：SpiralAbyss.skippedFloor"));
    assert!(error.contains("不允许空值"));
    assert_eq!(
      sqlx::query_scalar::<_, i64>("SELECT count(*) FROM main.GachaRecords")
        .fetch_one(&database)
        .await
        .unwrap(),
      0
    );
  });
}

/// 固定快照版本只接受 3；旧版本、未来版本和畸形版本均不接受。
/// @since Beta v0.14.2
#[test]
fn record_protocol_rejects_unknown_versions_separately() {
  let valid = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
  assert!(validate_snapshot(&valid).is_ok());
  let root: Value = serde_json::from_str(&valid).unwrap();
  let tables = &root["tables"];
  for unsupported in [1, 2, 4, u64::MAX] {
    for payload in [
      format!(r#"{{"version":{unsupported},"tables":{tables}}}"#),
      format!(r#"{{"tables":{tables},"version":{unsupported}}}"#),
    ] {
      assert_eq!(validate_snapshot(&payload).unwrap_err(), VERSION_UNSUPPORTED);
    }
  }
  for version in ["0", "-1", r#""3""#, "3.0", "3e0", "true", "null"] {
    let payload = format!(r#"{{"version":{version},"tables":{tables}}}"#);
    assert_eq!(validate_snapshot(&payload).unwrap_err(), INVALID, "{version}");
  }
  for invalid in [
    "[4]".to_owned(),
    format!(r#"{{"version":3,"version":3,"tables":{tables}}}"#),
    format!(r#"{{"tables":{tables}}}"#),
  ] {
    assert_eq!(validate_snapshot(&invalid).unwrap_err(), INVALID);
  }
}

/// 旧快照版本在数据库写入前拒绝，既有 v3 数据保持不变。
/// @since Beta v0.14.2
#[test]
fn legacy_snapshot_versions_reject_without_database_writes() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let valid = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    let records = validate_snapshot(&valid).unwrap();
    import_into_pool(&db, &records).await.unwrap();
    let before = export_from_pool(&db).await.unwrap();
    for version in [1, 2] {
      let mut old = serde_json::from_str::<Value>(&valid).unwrap();
      old["version"] = json!(version);
      assert_eq!(validate_snapshot(&old.to_string()).unwrap_err(), VERSION_UNSUPPORTED);
      assert_eq!(export_from_pool(&db).await.unwrap(), before);
    }
  });
}

/// 同名临时表不能遮蔽主库或结构检查；临时触发器阻止写入但不影响读取。
/// @since Beta v0.14.2
#[test]
fn temporary_objects_cannot_redirect_writes() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    sqlx::query("CREATE TEMP TABLE GachaRecords(id TEXT, name TEXT)").execute(&db).await.unwrap();
    sqlx::query("CREATE TEMP TABLE pragma_table_list(schema TEXT, name TEXT, type TEXT)")
      .execute(&db)
      .await
      .unwrap();
    sqlx::query("INSERT INTO temp.GachaRecords VALUES('shadow', 'untouched')")
      .execute(&db)
      .await
      .unwrap();
    let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
    let main_count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
    let temp_name: String =
      sqlx::query_scalar("SELECT name FROM temp.GachaRecords WHERE id = 'shadow'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(main_count, 1);
    assert_eq!(temp_name, "untouched");
    sqlx::query("CREATE TEMP TRIGGER unsafe_trigger AFTER INSERT ON main.GachaRecords BEGIN DELETE FROM GachaRecords; END")
        .execute(&db).await.unwrap();
    let another = snapshot(vec![gacha("101", "123456789", "新增")], vec![], vec![], vec![]);
    assert!(import_into_pool(&db, &validate_snapshot(&another).unwrap()).await.is_err());
    assert_eq!(export_from_pool(&db).await.unwrap(), input);
    let main_count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
    assert_eq!(main_count, 1);
  });
}

/// 普通表可只读导出；触发器和外键仍阻止补缺及采用，视图即使同列也不得读取。
/// @since Beta v0.14.2
#[test]
fn only_read_only_exports_allow_write_constraints_on_ordinary_tables() {
  tauri::async_runtime::block_on(async {
    let uid = "123456789";
    let local = snapshot(vec![], vec![], vec![combat(uid, 1)], vec![]);
    let mut row = combat(uid, 1);
    row["hasDetailData"] = json!(0);
    let incoming = snapshot(vec![], vec![], vec![row], vec![]);
    let extra = snapshot(vec![], vec![], vec![combat(uid, 2)], vec![]);
    for (ddl, reason) in [
      ("CREATE TRIGGER local_audit AFTER INSERT ON RoleCombat BEGIN SELECT 1; END", "触发器"),
      ("ALTER TABLE main.RoleCombat ADD COLUMN parent TEXT REFERENCES GachaRecords(id)", "外键"),
    ] {
      let db = pool().await;
      import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
      let preview = import_into_pool(&db, &validate_snapshot(&incoming).unwrap()).await.unwrap();
      assert_eq!(preview.role_combat.conflicts, 1);
      sqlx::query(ddl).execute(&db).await.unwrap();
      assert_eq!(export_from_pool(&db).await.unwrap(), local);
      let insert = import_into_pool(&db, &validate_snapshot(&extra).unwrap()).await;
      let adopt = adopt_from_pool(&db, &incoming, &preview.conflict_baselines).await;
      for result in [insert, adopt] {
        let error = result.err().unwrap();
        assert!(error.starts_with("SYNC_SCHEMA：RoleCombat") && error.contains(reason), "{error}");
      }
      assert_eq!(export_from_pool(&db).await.unwrap(), local);
    }
    let db = pool().await;
    import_into_pool(&db, &validate_snapshot(&local).unwrap()).await.unwrap();
    sqlx::raw_sql(
      "ALTER TABLE main.RoleCombat RENAME TO StoredCombat;
       CREATE VIEW main.RoleCombat AS SELECT * FROM StoredCombat;",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(export_from_pool(&db).await.unwrap_err().contains("缺少普通数据表"));
  });
}

/// 无关的大记录不影响小包导入；同键超限仍拒绝整包并保留发布限额。
/// @since Beta v0.14.2
#[test]
fn import_checks_field_limits_only_for_matching_rows() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let oversized = "x".repeat(MAX_FIELD_BYTES + 1);
    sqlx::query("INSERT INTO main.RoleCombat(uid,id,detail) VALUES ($1,$2,$3)")
      .bind("222222222")
      .bind(8_i64)
      .bind(&oversized)
      .execute(&db)
      .await
      .unwrap();
    let wish_only = snapshot(vec![gacha("100", "111111111", "测试")], vec![], vec![], vec![]);
    let stats = import_into_pool(&db, &validate_snapshot(&wish_only).unwrap()).await.unwrap();
    assert_eq!(stats.gacha_records.inserted, 1);
    assert_eq!(export_from_pool(&db).await.unwrap_err(), LIMIT);
    let instances = DbInstances::default();
    instances.0.write().await.insert(DATABASE_URL.into(), DbPool::Sqlite(db.clone()));
    let publish_error = export_sync_snapshot_internal(&instances).await.unwrap_err();
    assert!(publish_error.starts_with("SYNC_LIMIT：本机记录"));
    assert!(publish_error.contains("没有上传"));
    assert!(publish_error.contains("备份"));

    let mixed = snapshot(
      vec![gacha("101", "111111111", "必须回滚")],
      vec![],
      vec![combat("222222222", 8)],
      vec![],
    );
    let error = import_into_pool(&db, &validate_snapshot(&mixed).unwrap()).await.err().unwrap();
    assert_eq!(error, LIMIT);
    let wishes: Vec<String> = sqlx::query_scalar("SELECT id FROM main.GachaRecords ORDER BY id")
      .fetch_all(&db)
      .await
      .unwrap();
    assert_eq!(wishes, ["100"]);
    let length: i64 =
      sqlx::query_scalar("SELECT length(detail) FROM main.RoleCombat WHERE uid=$1 AND id=$2")
        .bind("222222222")
        .bind(8_i64)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(length, (MAX_FIELD_BYTES + 1) as i64);
  });
}

/// 两种旧版无跳层值不冲突；有实际跳层值时仍按真实冲突处理。
/// @since Beta v0.14.2
#[test]
fn absent_skipped_floor_is_identical_without_rewriting_existing_rows() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let row = abyss("123456789", 1);
    assert!(row["skippedFloor"].is_null());
    let absent = validate_snapshot(&snapshot(vec![], vec![row.clone()], vec![], vec![])).unwrap();
    import_into_pool(&db, &absent).await.unwrap();
    let mut row = row;
    row["skippedFloor"] = json!("09-10");
    row["totalStar"] = json!(9);
    let skipped = validate_snapshot(&snapshot(vec![], vec![row], vec![], vec![])).unwrap();
    let null_local = import_into_pool(&db, &skipped).await.unwrap();
    let result = serde_json::to_value(null_local).unwrap();
    assert_eq!(
      result["conflictDetails"][0]["changes"],
      json!([
        {"field":"totalStar","values":{"local":3,"snapshot":9}},
        {"field":"skippedFloor","values":{"local":null,"snapshot":"09-10"}}
      ])
    );
    sqlx::query("UPDATE main.SpiralAbyss SET skippedFloor=$1 WHERE uid=$2 AND id=$3")
      .bind("")
      .bind("123456789")
      .bind(1_i64)
      .execute(&db)
      .await
      .unwrap();
    let same = import_into_pool(&db, &absent).await.unwrap();
    assert_eq!(same.spiral_abyss.identical, 1);
    assert_eq!(same.spiral_abyss.conflicts, 0);
    assert!(same.conflict_details.is_empty());
    let different = import_into_pool(&db, &skipped).await.unwrap();
    assert_eq!(different.spiral_abyss.conflicts, 1);
    let retained: Option<String> =
      sqlx::query_scalar("SELECT skippedFloor FROM main.SpiralAbyss").fetch_one(&db).await.unwrap();
    assert_eq!(retained.as_deref(), Some(""));
  });
}

/// 不可由本版本安全导入的本地记录也不得导出并覆盖远端快照。
/// @since Beta v0.14.2
#[test]
fn export_rejects_unimportable_source() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    sqlx::query("INSERT INTO main.GachaRecords (id, uid, gachaType, uigfType, time, itemId, name, type, rank, count, updated) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
        .bind("100").bind("123456789").bind("301").bind("301").bind("2026-01-02 03:04:05")
        .bind("10001").bind("<PRIVATE_RECORD_SENTINEL>").bind("角色").bind("5").bind("1").bind("2026-01-02 03:04:05")
        .execute(&db).await.unwrap();
    assert_eq!(
      export_from_pool(&db).await.unwrap_err(),
      "SYNC_INVALID：GachaRecords.name（文本格式不受支持）；未更改数据库"
    );
    let count: i64 =
      sqlx::query_scalar("SELECT COUNT(*) FROM main.GachaRecords").fetch_one(&db).await.unwrap();
    assert_eq!(count, 1);
  });
}

/// 嵌套详情的语法与结构错误有区分，未知键与记录内容不出现在错误中。
/// @since Beta v0.14.2
#[test]
fn record_error_reports_safe_field_without_echoing_values() {
  let mut row = combat("123456789", 1);
  row["stat"] = json!("{invalid JSON PRIVATE_RECORD_SENTINEL");
  assert_eq!(
    validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap_err(),
    "SYNC_INVALID：RoleCombat.stat（不是有效的 JSON）；未更改数据库"
  );
  let mut row = combat("123456789", 1);
  let mut detail = parse_nested(&row["detail"]).unwrap();
  detail["PRIVATE_UNKNOWN_FIELD"] = json!("PRIVATE_RECORD_SENTINEL");
  row["detail"] = json!(detail.to_string());
  assert_eq!(
    validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap_err(),
    "SYNC_INVALID：RoleCombat.detail（JSON 详情的结构或字段值不受支持）；未更改数据库"
  );
}

/// 不导出其他表中的数据。
/// @since Beta v0.14.2
#[test]
fn export_never_selects_unlisted_tables() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    sqlx::query("INSERT INTO main.GachaBRecords(id,name) VALUES('unrelated','PRIVATE_SENTINEL')")
      .execute(&db)
      .await
      .unwrap();
    sqlx::query(
      "INSERT INTO main.UserAccount(uid,cookie) VALUES('unrelated','CREDENTIAL_SENTINEL')",
    )
    .execute(&db)
    .await
    .unwrap();
    let input = snapshot(vec![gacha("100", "123456789", "测试")], vec![], vec![], vec![]);
    import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
    let exported = export_from_pool(&db).await.unwrap();
    assert!(!exported.contains("PRIVATE_SENTINEL"));
    assert!(!exported.contains("GachaBRecords"));
    assert!(!exported.contains("CREDENTIAL_SENTINEL"));
    assert!(!exported.contains("UserAccount"));
  });
}

/// 校验器拒绝重复键、重复主键、未知列、格式欺骗及超大包。
/// @since Beta v0.14.2
#[test]
fn malicious_or_ambiguous_input_is_rejected() {
  let duplicate = r#"{"version":3,"version":3,"tables":{}}"#;
  assert!(validate_snapshot(duplicate).is_err());
  let duplicated_id = snapshot(
    vec![gacha("100", "111111111", "一"), gacha("100", "222222222", "二")],
    vec![],
    vec![],
    vec![],
  );
  assert!(validate_snapshot(&duplicated_id).is_err());
  let mut bad = gacha("100", "123456789", "一");
  bad["extra"] = json!("should not be dropped");
  assert!(validate_snapshot(&snapshot(vec![bad], vec![], vec![], vec![])).is_err());
  assert_eq!(validate_snapshot(&"x".repeat(MAX_SNAPSHOT_BYTES + 1)).unwrap_err(), LIMIT);
  let mut nested_duplicate = challenge("123456789", 1, "一期");
  nested_duplicate["mp"] = json!(r#"{"best":null,"best":null,"has_data":false,"challenge":[]}"#);
  assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![nested_duplicate])).is_err());
}

/// 业务数组和字段字节上限分别检查。
/// @since Beta v0.14.2
#[test]
fn snapshot_collection_and_field_limits_are_enforced() {
  let mut oversized = abyss("123456789", 1);
  oversized["floors"] = json!(" ".repeat(MAX_FIELD_BYTES + 1));
  assert_eq!(
    validate_snapshot(&snapshot(vec![], vec![oversized], vec![], vec![])).unwrap_err(),
    LIMIT
  );
  let mut oversized = challenge("123456789", 1, "一期");
  let mut details = parse_nested(&oversized["single"]).unwrap();
  details["challenge"][0]["monster"]["desc"] = json!(vec!["描述"; MAX_ARRAY + 1]);
  oversized["single"] = json!(details.to_string());
  assert_eq!(
    validate_snapshot(&snapshot(vec![], vec![], vec![], vec![oversized])).unwrap_err(),
    "SYNC_INVALID：HardChallenge.single.challenge[].monster.desc（数组超过 256 项上限；实际类型：数组）；未更改数据库"
  );
}

/// 本机时间期次可往返；UTC 或混合端点整包拒绝，原库不自动转换。
/// @since Beta v0.14.2
#[test]
fn challenge_local_schedule_roundtrips_and_rejects_utc_endpoints() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let local = challenge("123456789", 42, "本机期次");
    let input = snapshot(vec![], vec![], vec![], vec![local.clone()]);
    let records = validate_snapshot(&input).unwrap();
    import_into_pool(&source, &records).await.unwrap();
    let wire = export_from_pool(&source).await.unwrap();
    assert_eq!(wire, input);
    let imported = validate_snapshot(&wire).unwrap();
    assert_eq!(import_into_pool(&target, &imported).await.unwrap().hard_challenge.inserted, 1);
    assert_eq!(import_into_pool(&target, &imported).await.unwrap().hard_challenge.identical, 1);
    assert_legacy_retained(&source, &TABLES[3], &local).await;
    assert_legacy_retained(&target, &TABLES[3], &local).await;
    assert_eq!(export_from_pool(&target).await.unwrap(), wire);

    let before = export_from_pool(&source).await.unwrap();
    for (start, end) in [
      ("2026-01-15T23:00:00.000Z", "2026-01-29T23:00:00.000Z"),
      ("2026-01-15 23:00:00", "2026-01-29T23:00:00.000Z"),
      ("2026-01-15T23:00:00.000Z", "2026-01-29 23:00:00"),
    ] {
      let mut invalid = local.clone();
      invalid["startTime"] = json!(start);
      invalid["endTime"] = json!(end);
      let error =
        validate_snapshot(&snapshot(vec![], vec![], vec![], vec![invalid.clone()])).unwrap_err();
      assert!(error.starts_with("SYNC_INVALID：HardChallenge."), "{error}");
      assert_eq!(export_from_pool(&source).await.unwrap(), before);
      assert_eq!(export_from_pool(&target).await.unwrap(), wire);
      let trial = pool().await;
      seed_legacy_local(&trial, &TABLES[3], &invalid).await;
      assert!(
        export_from_pool(&trial).await.unwrap_err().starts_with("SYNC_INVALID：HardChallenge.")
      );
      assert_legacy_retained(&trial, &TABLES[3], &invalid).await;
    }
  });
}

/// 四个小数用时入口均由固定 v3 保留；整包保留祈愿，接收库的实际用时不变。
/// @since Beta v0.14.2
#[test]
fn fractional_challenge_sync_roundtrips_each_seconds_field_without_loss() {
  tauri::async_runtime::block_on(async {
    for (mode, path) in [
      ("single", "/best/second"),
      ("single", "/challenge/0/second"),
      ("mp", "/best/second"),
      ("mp", "/challenge/0/second"),
    ] {
      let source = pool().await;
      let target = pool().await;
      let wish = gacha("100", "123456789", "测试");
      let mut row = challenge("123456789", 1, "一期");
      let mut detail = parse_nested(&row["single"]).unwrap();
      *detail.pointer_mut(path).unwrap() = json!(52.5);
      row[mode] = json!(detail.to_string());
      let integer_wire = snapshot(vec![wish.clone()], vec![], vec![], vec![row.clone()]);
      assert!(validate_snapshot(&integer_wire).is_ok());
      seed_legacy_local(&source, &TABLES[0], &wish).await;
      seed_legacy_local(&source, &TABLES[3], &row).await;

      let exported = export_from_pool(&source).await.unwrap();
      assert_eq!(serde_json::from_str::<Value>(&exported).unwrap()["version"], json!(3));
      let snapshot = validate_snapshot(&exported).unwrap();
      let first = import_into_pool(&target, &snapshot).await.unwrap();
      assert_eq!((first.hard_challenge.inserted, first.gacha_records.inserted), (1, 1));
      assert_legacy_retained(&source, &TABLES[3], &row).await;
      assert_legacy_retained(&target, &TABLES[3], &row).await;
      assert_legacy_retained(&target, &TABLES[0], &wish).await;
      let second = import_into_pool(&target, &snapshot).await.unwrap();
      assert_eq!((second.hard_challenge.identical, second.hard_challenge.conflicts), (1, 0));
      assert_eq!((second.gacha_records.identical, second.gacha_records.conflicts), (1, 0));
      assert_eq!(export_from_pool(&target).await.unwrap(), exported);
    }
  });
}

/// 为兼容旧字段而重新序列化危战详情时，仍保留完整的业务用时。
/// @since Beta v0.14.2
#[test]
fn fractional_challenge_sync_preserves_seconds_when_projecting_json() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let mut row = challenge("123456789", 1, "一期");
    let seconds = "24.5";
    let mode = row["single"].as_str().unwrap().replacen(
      "\"second\":12",
      &format!("\"second\":{seconds}"),
      1,
    );
    // 另一个旧字段使快照必须重新序列化，不能仅原样转发原 JSON 字符串。
    row["single"] = json!(mode.replace("\"type\":\"0\"", "\"type\":0"));
    seed_legacy_local(&source, &TABLES[3], &row).await;

    let exported = export_from_pool(&source).await.unwrap();
    let records = validate_snapshot(&exported).unwrap();
    import_into_pool(&target, &records).await.unwrap();
    let stored: String =
      sqlx::query_scalar("SELECT single FROM main.HardChallenge").fetch_one(&target).await.unwrap();
    let elapsed = stored.split_once("\"second\":").unwrap().1.split([',', '}']).next().unwrap();
    assert_eq!(elapsed.parse::<f64>().unwrap(), seconds.parse::<f64>().unwrap());
    assert!(stored.contains("\"type\":\"0\""));
    assert_legacy_retained(&source, &TABLES[3], &row).await;
    let repeat = import_into_pool(&source, &records).await.unwrap();
    assert_eq!((repeat.hard_challenge.identical, repeat.hard_challenge.conflicts), (1, 0));

    // 邻近但不同的成绩不能被比较器视作相同或覆盖本地成绩。
    let mut different = records;
    let stored_value = different[3][0]["single"].as_str().unwrap();
    different[3][0]["single"] = json!(stored_value.replacen(seconds, "1.577777777777", 1));
    let conflict = import_into_pool(&target, &different).await.unwrap();
    assert_eq!((conflict.hard_challenge.conflicts, conflict.hard_challenge.identical), (1, 0));
    assert_eq!(export_from_pool(&target).await.unwrap(), exported);
  });
}

/// 固定 v3 保留小数用时，但不接受字符串、负数、超范围值或小数难度。
/// @since Beta v0.14.2
#[test]
fn fractional_challenge_sync_keeps_value_and_structure_limits() {
  let mut row = challenge("123456789", 1, "一期");
  let mode = parse_nested(&row["single"]).unwrap();
  for (path, value, expected) in [
    ("/best/second", json!(-0.25), ".single.best.second"),
    ("/best/second", json!(1_000_000.5), ".single.best.second"),
    ("/challenge/0/second", json!("52.5"), ".single.challenge[].second"),
    ("/challenge/0/second", Value::Null, ".single.challenge[].second"),
    ("/best/difficulty", json!(5.5), ".single.best.difficulty"),
    ("/challenge/0/teams/0/level", json!(90.5), ".single.challenge[].teams[].level"),
  ] {
    let mut details = mode.clone();
    *details.pointer_mut(path).unwrap() = value;
    row["single"] = json!(details.to_string());
    let raw = snapshot(vec![], vec![], vec![], vec![row.clone()]);
    let mut wire = serde_json::from_str::<Value>(&raw).unwrap();
    wire["version"] = json!(3);
    let error = validate_snapshot(&wire.to_string()).unwrap_err();
    assert!(error.starts_with(&format!("SYNC_INVALID：HardChallenge{expected}（")), "{error}");
  }
}

/// 同一坏字段在上传和外部快照中报告同一脱敏路径，不回写本机记录。
/// @since Beta v0.14.2
#[test]
fn challenge_sync_diagnostics_identify_the_nested_field_in_both_directions() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let mut row = challenge("999000101", 31, "PRIVATE_NAME_SENTINEL");
    let mut mp = parse_nested(&row["single"]).unwrap();
    mp["challenge"][0]["best_avatar"][0]["type"] = json!(99);
    row["mp"] = json!(mp.to_string());
    let untrusted = snapshot(vec![], vec![], vec![], vec![row.clone()]);
    let expected = "SYNC_INVALID：HardChallenge.mp.challenge[].best_avatar[].type（须为 0 到 2 的整数；实际类型：数字）；未更改数据库";
    assert_eq!(validate_snapshot(&untrusted).unwrap_err(), expected);
    seed_legacy_local(&db, &TABLES[3], &row).await;
    assert_eq!(export_from_pool(&db).await.unwrap_err(), expected);
    assert_legacy_retained(&db, &TABLES[3], &row).await;
  });
}

/// 实机报告的数字标签只在本机投影为文本：导出使用文本表示、同键判同、本机不改写。
/// @since Beta v0.14.2
#[test]
fn local_mp_numeric_monster_tag_types_export_as_equivalent_text() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let table = &TABLES[3];
    let mut canonical = challenge("999000101", 31, "合成标签期次");
    let mut wire_mp = parse_nested(&canonical["single"]).unwrap();
    let mut local_mp = wire_mp.clone();
    let cases = [
      (json!(0), "0"),
      (json!(1.0), "1"),
      (json!(-0.0), "0"),
      (json!(1.25), "1.25"),
      (json!(9_007_199_254_740_993_u64), "9007199254740993"),
    ];
    let tag = |kind: Value| json!({"type":kind,"desc":"{SPRITE_PRESET#11001}元素"});
    wire_mp["challenge"][0]["monster"]["tags"] =
      Value::Array(cases.iter().map(|(_, text)| tag(json!(text))).collect());
    local_mp["challenge"][0]["monster"]["tags"] =
      Value::Array(cases.into_iter().map(|(number, _)| tag(number)).collect());
    canonical["mp"] = json!(wire_mp.to_string());
    let mut local = canonical.clone();
    local["mp"] = json!(local_mp.to_string());
    let untrusted = snapshot(vec![], vec![], vec![], vec![local.clone()]);
    assert_eq!(
      validate_snapshot(&untrusted).unwrap_err(),
      "SYNC_INVALID：HardChallenge.mp.challenge[].monster.tags[].type（须为文本；实际类型：数字）；未更改数据库"
    );
    seed_legacy_local(&source, table, &local).await;
    let expected = snapshot(vec![], vec![], vec![], vec![canonical]);
    let exported = export_from_pool(&source).await.unwrap();
    assert_eq!(exported, expected);
    let rows = validate_snapshot(&exported).unwrap();
    let stats = import_into_pool(&source, &rows).await.unwrap();
    assert_eq!((stats.hard_challenge.identical, stats.hard_challenge.conflicts), (1, 0));
    assert!(stats.conflict_details.is_empty());
    assert_legacy_retained(&source, table, &local).await;
    assert_eq!(import_into_pool(&target, &rows).await.unwrap().hard_challenge.inserted, 1);
    assert_eq!(export_from_pool(&target).await.unwrap(), expected);
  });
}

/// 只兼容该字段的数字编码，不改变标签描述或接收布尔、空值以及对象。
/// @since Beta v0.14.2
#[test]
fn monster_tag_projection_does_not_coerce_unrelated_or_non_numeric_values() {
  tauri::async_runtime::block_on(async {
    let table = &TABLES[3];
    for (field, value, observed) in [
      ("type", json!(true), "布尔值"),
      ("type", Value::Null, "空值"),
      ("type", json!({"value":1}), "对象"),
      ("desc", json!(1), "数字"),
    ] {
      let db = pool().await;
      let mut row = challenge("999000101", 31, "合成标签期次");
      let mut mp = parse_nested(&row["single"]).unwrap();
      mp["challenge"][0]["monster"]["tags"][0][field] = value;
      row["mp"] = json!(mp.to_string());
      seed_legacy_local(&db, table, &row).await;
      assert_eq!(
        export_from_pool(&db).await.unwrap_err(),
        format!(
          "SYNC_INVALID：HardChallenge.mp.challenge[].monster.tags[].{field}（须为文本；实际类型：{observed}）；未更改数据库"
        )
      );
      assert_legacy_retained(&db, table, &row).await;
    }
  });
}

/// 缺字段、错误类型和未知附加键可区分，但报告不能回显原始文本或键。
/// @since Beta v0.14.2
#[test]
fn challenge_sync_diagnostics_do_not_echo_unknown_keys_or_raw_values() {
  let mut row = challenge("999000101", 31, "PRIVATE_NAME_SENTINEL");
  let normal = parse_nested(&row["single"]).unwrap();
  let mut mp = normal.clone();
  mp["challenge"][0]["best_avatar"][0].as_object_mut().unwrap().remove("dps");
  row["mp"] = json!(mp.to_string());
  let issue = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap_err();
  assert_eq!(
    issue,
    "SYNC_INVALID：HardChallenge.mp.challenge[].best_avatar[].dps（缺少必要字段；实际类型：缺失）；未更改数据库"
  );

  mp = normal.clone();
  mp["challenge"][0]["best_avatar"][0]["type"] = json!("PRIVATE_VALUE_SENTINEL");
  row["mp"] = json!(mp.to_string());
  let issue = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap_err();
  assert_eq!(
    issue,
    "SYNC_INVALID：HardChallenge.mp.challenge[].best_avatar[].type（须为 0 到 2 的整数；实际类型：文本）；未更改数据库"
  );

  mp = normal.clone();
  mp["challenge"][0]["monster"]["tags"][0]["PRIVATE_KEY_SENTINEL"] =
    json!("PRIVATE_VALUE_SENTINEL");
  row["mp"] = json!(mp.to_string());
  let issue = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).unwrap_err();
  assert_eq!(
    issue,
    "SYNC_INVALID：HardChallenge.mp.challenge[].monster.tags[]（含未知字段，未显示其名称；实际类型：对象）；未更改数据库"
  );

  mp = normal;
  mp["challenge"][0]["monster"]["icon"] = json!("https://example.invalid/PRIVATE_URL_SENTINEL");
  row["mp"] = json!(mp.to_string());
  let issue = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).unwrap_err();
  assert_eq!(
    issue,
    "SYNC_INVALID：HardChallenge.mp.challenge[].monster.icon（图片路径不符合同步白名单；实际类型：文本）；未更改数据库"
  );
}

/// 安全的本地与官方静态路径均可使用；拒绝任意域、动态路径和 URL 归一化欺骗。
/// @since Beta v0.14.2
#[test]
fn image_boundaries_allow_only_known_static_paths() {
  for url in [
    "",
    "/icon/enemy/test.webp",
    "/icon/element/火元素.webp",
    "/WIKI/character/10001.webp",
    "https://act-webstatic.mihoyo.com/game_record/genshin/avatar_prop/avatar_prop_2000.png",
    "https://act-webstatic.hoyoverse.com:443/game_record/genshin/enemy_icon/UI_MonsterIcon_Test.webp",
    "https://webstatic.mihoyo.com/upload/static-resource/2022/02/24/abc_123.jpg",
    "https://fastcdn.hoyoverse.com/static-resource-v2/2026/01/02/abc_123.jpeg",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon/u3ce5g/UI_Test.png",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_avatar_side_icon_u3ce5g/UI_Test.png",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_monster_icon_u3ce5g/UI_Test.webp",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_role_combat_u3ce5g/UI_Test.png",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/static/player/UI_Test.png",
  ] {
    assert!(safe_image(&json!(url)), "known image rejected: {url}");
  }
  for url in [
    "https://example.com/a.png",
    "//example.com/a.png",
    "data:image/svg+xml,x",
    "/icon/../a.png",
    "/icon/%2e%2e/a.png",
    "/icon//a.png",
    "/@fs/a.png",
    "http://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png",
    "https://act-webstatic.mihoyo.com.evil.example/game_record/genshin/enemy_icon/x.png",
    "https://act-webstatic.mihoyo.com:444/game_record/genshin/enemy_icon/x.png",
    "https://user@act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png",
    "https://@act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png",
    "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png?",
    "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.png#",
    "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/x.svg",
    "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/../x.png",
    "https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon/%2e%2e/x.png",
    r"https://act-webstatic.mihoyo.com/game_record/genshin/enemy_icon\x.png",
    "https://act-webstatic.mihoyo.com/api/redirect/x.png",
    "https://fastcdn.mihoyo.com/static-resource-v2/not/dated/icon.png",
    "https://upload-bbs.mihoyo.com/upload/2026/01/02/user-content.jpg",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/api/x.png",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon_evil/path/../x.png",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon/x.svg",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon/x.png?redirect=evil",
    "https://act-webstatic.mihoyo.com/hk4e/e20200928calculate/item_icon_evil.example/x.png",
  ] {
    assert!(!safe_image(&json!(url)), "dangerous image accepted: {url}");
  }
  let mut row = challenge("123456789", 1, "一期");
  let mut details = parse_nested(&row["single"]).unwrap();
  details["challenge"][0]["monster"]["icon"] = json!("https://example.com/a.png");
  row["single"] = json!(details.to_string());
  assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).is_err());
}

/// 写入模拟历史客户端或备份恢复产生的本机记录，不把它当作外部快照输入。
/// @since Beta v0.14.2
async fn seed_legacy_local(db: &SqlitePool, table: &Table, row: &Value) {
  let mut tx = db.begin().await.unwrap();
  let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
  insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
  tx.commit().await.unwrap();
}

/// 比较和导出均不得改动本机原始字面值、战绩或附加数据。
/// @since Beta v0.14.2
async fn assert_legacy_retained(db: &SqlitePool, table: &Table, row: &Value) {
  let mut tx = db.begin().await.unwrap();
  let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
  let raw = row.as_object().unwrap();
  assert_eq!(existing_row(&mut tx, table, &projection, raw).await.unwrap().as_ref(), Some(raw));
}

/// 验证单一历史写法不阻断四表快照，且源库未改写、外部快照仍拒绝未转换的记录。
/// @since Beta v0.14.2
async fn assert_legacy_roundtrip(index: usize, legacy: &Value, expected: &Value) {
  let fixtures = [
    gacha("101", "123456789", "测试"),
    abyss("123456789", 1),
    combat("123456789", 1),
    challenge("123456789", 1, "测试"),
  ];
  let payload = |row: &Value| {
    let mut fixtures = fixtures.clone();
    fixtures[index] = row.clone();
    let [g, a, c, h] = fixtures;
    snapshot(vec![g], vec![a], vec![c], vec![h])
  };
  assert!(validate_snapshot(&payload(legacy)).is_err());
  let source = pool().await;
  let target = pool().await;
  for (i, table) in TABLES.iter().enumerate() {
    seed_legacy_local(&source, table, if i == index { legacy } else { &fixtures[i] }).await;
  }
  let exported = export_from_pool(&source).await.unwrap();
  assert_eq!(exported, payload(expected));
  let records = validate_snapshot(&exported).unwrap();
  import_into_pool(&target, &records).await.unwrap();
  assert_eq!(export_from_pool(&target).await.unwrap(), exported);
  let repeated = import_into_pool(&source, &records).await.unwrap();
  for stats in
    [repeated.gacha_records, repeated.spiral_abyss, repeated.role_combat, repeated.hard_challenge]
  {
    assert_eq!((stats.inserted, stats.identical, stats.conflicts), (0, 1, 0));
  }
  assert!(repeated.conflict_details.is_empty());
  assert_eq!(repeated.omitted_conflicts, 0);
  assert_legacy_retained(&source, &TABLES[index], legacy).await;
}

/// 旧版 UIGF 的空道具 ID 表示未知；只投影为同步允许的 null。
/// @since Beta v0.14.2
#[test]
fn legacy_local_wish_without_item_id_roundtrips() {
  tauri::async_runtime::block_on(async {
    let mut legacy = gacha("100", "123456789", "冷刃");
    legacy["itemId"] = json!("");
    let mut expected = legacy.clone();
    expected["itemId"] = Value::Null;
    assert_legacy_roundtrip(0, &legacy, &expected).await;
  });
}

/// 数字默认值经过旧驱动写入为 "1.0"；仅本机投影可将其转换成整数文本。
/// @since Beta v0.14.2
#[test]
fn legacy_local_wish_default_count_roundtrips() {
  tauri::async_runtime::block_on(async {
    let expected = gacha("100", "123456789", "冷刃");
    let mut legacy = expected.clone();
    legacy["count"] = json!("1.0");
    assert_legacy_roundtrip(0, &legacy, &expected).await;

    let db = pool().await;
    legacy["count"] = json!("2.0");
    seed_legacy_local(&db, &TABLES[0], &legacy).await;
    assert!(
      export_from_pool(&db).await.unwrap_err().starts_with("SYNC_INVALID：GachaRecords.count")
    );
  });
}

/// 旧版 UIGF 的空星级表示未填，正常星级仍参与同键比较。
/// @since Beta v0.14.2
#[test]
fn legacy_local_wish_empty_rank_roundtrips() {
  tauri::async_runtime::block_on(async {
    let mut legacy = gacha("100", "123456789", "冷刃");
    legacy["rank"] = json!("");
    let mut expected = legacy.clone();
    expected["rank"] = Value::Null;
    assert_legacy_roundtrip(0, &legacy, &expected).await;
  });
}

/// 旧快照仍能读取字面缺名；只在比较缺名记录时等价，不覆盖历史名称。
/// @since Beta v0.14.2
#[test]
fn legacy_local_wish_undefined_name_matches_missing_but_not_real_name() {
  tauri::async_runtime::block_on(async {
    let target = pool().await;
    let old = gacha("100", "123456789", "undefined");
    let payload = |wish| snapshot(vec![wish], vec![], vec![], vec![]);
    let records = validate_snapshot(&payload(old.clone())).unwrap();
    import_into_pool(&target, &records).await.unwrap();
    assert_legacy_retained(&target, &TABLES[0], &old).await;
    let expected = gacha("100", "123456789", "");

    for missing_value in [Value::Null, json!("")] {
      let live = pool().await;
      let mut missing = expected.clone();
      missing["name"] = missing_value;
      seed_legacy_local(&live, &TABLES[0], &missing).await;
      let stats = import_into_pool(&live, &records).await.unwrap();
      assert_eq!((stats.gacha_records.identical, stats.gacha_records.conflicts), (1, 0));
      assert_legacy_retained(&live, &TABLES[0], &missing).await;
    }

    assert_eq!(export_from_pool(&target).await.unwrap(), payload(expected));
    let named = validate_snapshot(&payload(gacha("100", "123456789", "冷刃"))).unwrap();
    let stats = import_into_pool(&target, &named).await.unwrap();
    assert_eq!((stats.gacha_records.identical, stats.gacha_records.conflicts), (0, 1));
    assert_legacy_retained(&target, &TABLES[0], &old).await;
  });
}

/// 非空约束按插入后的值检查；只能以已有文本缺省满足祈愿列。
/// @since Beta v0.14.2
#[test]
fn legacy_local_wish_matches_not_null_storage_projection() {
  tauri::async_runtime::block_on(async {
    let target = pool().await;
    sqlx::raw_sql("DROP TABLE GachaRecords; CREATE TABLE GachaRecords (id TEXT PRIMARY KEY NOT NULL, uid TEXT, gachaType TEXT, uigfType TEXT, time TEXT, itemId TEXT NOT NULL, name TEXT, type TEXT NOT NULL, rank TEXT NOT NULL, count TEXT, updated TEXT);")
        .execute(&target)
        .await
        .unwrap();
    let mut row = gacha("100", "123456789", "冷刃");
    for field in ["itemId", "type", "rank"] {
      row[field] = Value::Null;
    }
    let wire = snapshot(vec![row], vec![], vec![], vec![]);
    let records = validate_snapshot(&wire).unwrap();
    let stats = import_into_pool(&target, &records).await.unwrap();
    assert_eq!(stats.gacha_records.inserted, 1);
    let stored: (String, String, String) =
      sqlx::query_as("SELECT itemId, type, rank FROM GachaRecords")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(stored, ("".into(), "null".into(), "null".into()));
    assert_eq!(export_from_pool(&target).await.unwrap(), wire);
  });
}

/// 旧导入省略名称时不阻断整包；缺名按同步允许的空字符串处理，原库仍保留 NULL。
/// @since Beta v0.14.2
#[test]
fn legacy_local_wish_without_name_roundtrips() {
  tauri::async_runtime::block_on(async {
    let mut legacy = gacha("100", "123456789", "");
    legacy["name"] = Value::Null;
    let mut expected = legacy.clone();
    expected["name"] = json!("");
    assert_legacy_roundtrip(0, &legacy, &expected).await;
  });
}

/// 验证 v3 的历史记录在整包、原库及接收库中均保持原样。
/// @since Beta v0.14.2
async fn assert_v3_roundtrip(index: usize, row: &Value, column: &str, path: &str) {
  let table = &TABLES[index];
  let source = pool().await;
  let target = pool().await;
  let wish = gacha("101", "123456789", "测试");
  seed_legacy_local(&source, &TABLES[0], &wish).await;
  seed_legacy_local(&source, table, row).await;
  let exported = export_from_pool(&source)
    .await
    .unwrap_or_else(|error| panic!("{}.{column}{path}: {error}", table.name));
  let mut root: Value = serde_json::from_str(&exported).unwrap();
  assert_eq!(root["version"], json!(3), "{}.{column}{path}", table.name);
  assert_eq!(&root["tables"][table.name][0], row);
  assert_eq!(root["tables"]["GachaRecords"][0], wish);
  let records = validate_snapshot(&exported).unwrap();
  for version in [1, 2] {
    root["version"] = json!(version);
    let error = validate_snapshot(&root.to_string()).unwrap_err();
    assert_eq!(error, VERSION_UNSUPPORTED, "{}.{column}{path}", table.name);
  }
  let first = import_into_pool(&target, &records).await.unwrap();
  assert_eq!(first.gacha_records.inserted, 1);
  let first = if index == 1 { first.spiral_abyss } else { first.role_combat };
  assert_eq!((first.inserted, first.identical, first.conflicts), (1, 0, 0));
  assert_legacy_retained(&source, table, row).await;
  assert_legacy_retained(&target, table, row).await;
  let repeat = import_into_pool(&source, &records).await.unwrap();
  let repeat = if index == 1 { repeat.spiral_abyss } else { repeat.role_combat };
  assert_eq!((repeat.inserted, repeat.identical, repeat.conflicts), (0, 1, 0));
}

/// 分别验证深渊六种排行可保留缺省星级；不改变角色阵容的星级规则。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_preserves_each_missing_abyss_rank_star() {
  tauri::async_runtime::block_on(async {
    for column in [
      "revealRank",
      "defeatRank",
      "damageRank",
      "takeDamageRank",
      "normalSkillRank",
      "energySkillRank",
    ] {
      let mut row = abyss("123456789", 1);
      row[column] = json!(r#"[{"id":10001,"value":12}]"#);
      assert_v3_roundtrip(1, &row, column, "/0/star").await;
    }
  });
}

/// 每个旧剧诗字段单独省略时，仍可保留其它字段并往返同步。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_preserves_each_missing_combat_field() {
  tauri::async_runtime::block_on(async {
    for (column, pointer, name) in [
      ("stat", "", "coin_num"),
      ("detail", "/detail_stat", "coin_num"),
      ("stat", "", "avatar_bonus_num"),
      ("detail", "/detail_stat", "avatar_bonus_num"),
      ("stat", "", "rent_cnt"),
      ("detail", "/detail_stat", "rent_cnt"),
      ("detail", "/fight_statisic/max_defeat_avatar", "avatar_icon"),
      ("detail", "/fight_statisic/max_damage_avatar", "avatar_icon"),
      ("detail", "/fight_statisic/max_take_damage_avatar", "avatar_icon"),
      ("detail", "/fight_statisic/total_coin_consumed", "avatar_icon"),
      ("detail", "/fight_statisic/shortest_avatar_list/0", "avatar_icon"),
      ("detail", "/rounds_data/0/choice_cards/0", "desc"),
      ("detail", "/rounds_data/0/choice_cards/0", "is_enhanced"),
      ("detail", "/rounds_data/0/buffs/0", "level_effect"),
    ] {
      let mut row = combat("123456789", 1);
      let mut info = parse_nested(&row[column]).unwrap();
      if pointer.starts_with("/fight_statisic/") {
        let summary = json!({"avatar_id":10001,"avatar_icon":"","value":12,"rarity":5});
        if pointer.ends_with("/0") {
          info["fight_statisic"]["shortest_avatar_list"] = json!([summary]);
        } else {
          *info.pointer_mut(pointer).unwrap() = summary;
        }
      }
      let omission = info.pointer_mut(pointer).unwrap().as_object_mut().unwrap().remove(name);
      assert!(omission.is_some(), "{column}{pointer}/{name}");
      row[column] = json!(info.to_string());
      assert_v3_roundtrip(2, &row, column, &format!("{pointer}/{name}")).await;
    }
  });
}

/// 逐个核对可空字段：缺失与 null 均能往返，二者之间的变化必须先报告冲突再显式采用。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_distinguishes_missing_and_null_record_fields() {
  tauri::async_runtime::block_on(async {
    for (column, pointer, key) in [
      ("detail", "", "detail_stat"),
      ("detail", "/rounds_data/0", "finish_date_time"),
      ("detail", "/rounds_data/0", "splendour_buff"),
      ("detail", "/rounds_data/0/buffs/0", "level_effect"),
      ("detail", "/rounds_data/0/splendour_buff/buffs/0", "level_effect"),
      ("blings", "/0", "side_icon"),
    ] {
      let db = pool().await;
      let uid = "123456789";
      let mut theater = combat(uid, 1);
      let mut hard = challenge(uid, 1, "测试");
      let is_combat = column == "detail";
      let row = if is_combat { &mut theater } else { &mut hard };
      let mut data = parse_nested(&row[column]).unwrap();
      let fields = data.pointer_mut(pointer).unwrap().as_object_mut().unwrap();
      assert!(fields.remove(key).is_some());
      row[column] = json!(data.to_string());
      let missing = snapshot(vec![], vec![], vec![theater.clone()], vec![hard.clone()]);
      data.pointer_mut(pointer).unwrap()[key] = Value::Null;
      let row = if is_combat { &mut theater } else { &mut hard };
      row[column] = json!(data.to_string());
      let null = snapshot(vec![], vec![], vec![theater], vec![hard]);
      let fingerprint = validate_snapshot_fingerprint(&missing).unwrap();
      assert!(!fingerprint.matches(&validate_snapshot_fingerprint(&null).unwrap()));
      import_into_pool(&db, &validate_snapshot(&missing).unwrap()).await.unwrap();
      for (before, after) in [(&missing, &null), (&null, &missing)] {
        let records = validate_snapshot(after).unwrap();
        let preview = import_into_pool(&db, &records).await.unwrap();
        let stats = if is_combat { preview.role_combat } else { preview.hard_challenge };
        assert_eq!(stats.conflicts, 1, "{column}{pointer}/{key}");
        assert_eq!(export_from_pool(&db).await.unwrap(), *before);
        let adopted = adopt_from_pool(&db, after, &preview.conflict_baselines).await.unwrap();
        assert_eq!(adopted.role_combat.adopted + adopted.hard_challenge.adopted, 1);
        assert_eq!(export_from_pool(&db).await.unwrap(), *after);
        let repeat = import_into_pool(&db, &records).await.unwrap();
        assert_eq!((repeat.role_combat.identical, repeat.hard_challenge.identical), (1, 1));
      }
    }
  });
}

/// 两种导出器的普通助益可以是卡片或带卡片字段的等级型助益，辉彩祝福只接受等级型。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_validates_round_buff_variants() {
  tauri::async_runtime::block_on(async {
    let mut row = combat("123456789", 1);
    let mut detail = parse_nested(&row["detail"]).unwrap();
    let round = &mut detail["rounds_data"][0];
    let card = json!({"name":"卡片","icon":"","id":1,"desc":"<color=#abc>说明</color>"});
    let mixed = json!({"name":"助益","icon":"","level":2,"level_effect":[],
                       "id":0,"desc":null,"is_enhanced":false});
    round["buffs"] = json!([card, mixed]);
    row["detail"] = json!(detail.to_string());
    assert_v3_roundtrip(2, &row, "detail", "/rounds_data/0/buffs").await;

    let round = &mut detail["rounds_data"][0];
    for invalid in [
      json!({"name":"卡片","icon":"","id":1}),
      json!({"name":"卡片","icon":"","desc":"说明"}),
      json!({"name":"卡片","icon":"","id":1,"desc":null}),
      json!({"name":"卡片","icon":"","id":1,"desc":"说明","level":"1"}),
      json!({"name":"助益","icon":"","level":1,"id":-1}),
      json!({"name":"助益","icon":"","level":1,"desc":"<img src=x>"}),
      json!({"name":"助益","icon":"","level":1,"is_enhanced":0}),
      json!({"name":"助益","icon":"","level":1,"extra":false}),
    ] {
      round["buffs"] = json!([invalid]);
      assert!(!combat_round(round), "{invalid}");
    }
    round["buffs"] = json!([mixed]);
    round["splendour_buff"]["buffs"] = json!([card]);
    assert!(!combat_round(round));
  });
}

/// 仅在详情统计缺失或为空时按概况校验，不能绕过月谕难度的成对字段要求。
/// @since Beta v0.14.2
#[test]
fn missing_combat_detail_stat_uses_schedule_difficulty() {
  let mut row = combat("123456789", 1);
  let mut detail = parse_nested(&row["detail"]).unwrap();
  let round = detail["rounds_data"][0].as_object_mut().unwrap();
  round.remove("is_tarot");
  round.remove("tarot_serial_no");
  detail.as_object_mut().unwrap().remove("detail_stat");
  for difficulty in [4, 5] {
    let mut summary = stat();
    summary["difficulty_id"] = json!(difficulty);
    row["stat"] = json!(summary.to_string());
    for nullable in [false, true] {
      let mut data = detail.clone();
      if nullable {
        data["detail_stat"] = Value::Null;
      }
      row["detail"] = json!(data.to_string());
      let wire = snapshot(vec![], vec![], vec![row.clone()], vec![]);
      assert_eq!(validate_snapshot(&wire).is_ok(), difficulty == 4);
    }
  }
}

/// 固定 v3 发布并保留两处增益词条；旧版本明确拒绝。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_publishes_combat_effect_links_and_rejects_history() {
  tauri::async_runtime::block_on(async {
    let base = combat("123456789", 1);
    for path in [
      "/rounds_data/0/buffs/0/level_effect/0",
      "/rounds_data/0/splendour_buff/buffs/0/level_effect/0",
    ] {
      let source = pool().await;
      let mut row = base.clone();
      let mut detail = parse_nested(&row["detail"]).unwrap();
      detail.pointer_mut(path).unwrap()["links"] =
        json!({"123":{"id":123,"name":"术语","desc":"说明"}});
      row["detail"] = json!(detail.to_string());
      let mut root: Value =
        serde_json::from_str(&snapshot(vec![], vec![], vec![row.clone()], vec![])).unwrap();
      for version in [1, 2] {
        root["version"] = json!(version);
        assert_eq!(validate_snapshot(&root.to_string()).unwrap_err(), VERSION_UNSUPPORTED);
      }
      seed_legacy_local(&source, &TABLES[2], &row).await;
      let exported: Value =
        serde_json::from_str(&export_from_pool(&source).await.unwrap()).unwrap();
      root["version"] = json!(SNAPSHOT_VERSION);
      assert_eq!(exported, root, "{path}");
    }
  });
}

/// 新版同步保留安全展示位置的短颜色和内置词条，不扩展旧版本。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_preserves_safe_challenge_descriptions() {
  tauri::async_runtime::block_on(async {
    let text = "{LINK#N210101}<color=#0af>护盾</color>{/LINK} &amp; 体力";
    let mut combat = combat("123456789", 1);
    let mut detail = parse_nested(&combat["detail"]).unwrap();
    for path in [
      "/rounds_data/0/splendour_buff/summary/desc",
      "/rounds_data/0/splendour_buff/buffs/0/level_effect/0/name",
      "/rounds_data/0/buffs/0/level_effect/0/desc",
      "/rounds_data/0/choice_cards/0/desc",
    ] {
      *detail.pointer_mut(path).unwrap() = json!(text);
    }
    let mut challenge = challenge("123456789", 1, "一期");
    let mut single = parse_nested(&challenge["single"]).unwrap();
    single["challenge"][0]["monster"]["desc"] = json!([text]);
    combat["detail"] = json!(detail.to_string());
    challenge["single"] = json!(single.to_string());
    for (index, row) in [(2, combat), (3, challenge)] {
      let db = pool().await;
      seed_legacy_local(&db, &TABLES[index], &row).await;
      let wire = export_from_pool(&db).await.unwrap();
      let target = pool().await;
      import_into_pool(&target, &validate_snapshot(&wire).unwrap()).await.unwrap();
      assert_legacy_retained(&target, &TABLES[index], &row).await;
      let mut wire: Value = serde_json::from_str(&wire).unwrap();
      assert_eq!(wire["version"], SNAPSHOT_VERSION);
      for version in [1, 2] {
        wire["version"] = json!(version);
        assert_eq!(validate_snapshot(&wire.to_string()).unwrap_err(), VERSION_UNSUPPORTED);
      }
    }
  });
}

/// 固定 v3 强制重新序列化后仍保留完全相同的小数用时。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_preserves_fractional_challenge_time() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let mut abyss = abyss("123456789", 1);
    abyss["damageRank"] = json!(r#"[{"id":10001,"value":12}]"#);
    let mut challenge = challenge("123456789", 1, "一期");
    let seconds = "1.5777777777770001";
    challenge["single"] = json!(
      challenge["single"]
        .as_str()
        .unwrap()
        .replacen("\"second\":12", &format!("\"second\":{seconds}"), 1)
        .replace("\"type\":\"0\"", "\"type\":0")
    );
    seed_legacy_local(&source, &TABLES[1], &abyss).await;
    seed_legacy_local(&source, &TABLES[3], &challenge).await;
    let exported = export_from_pool(&source).await.unwrap();
    assert_eq!(serde_json::from_str::<Value>(&exported).unwrap()["version"], json!(3));
    let records = validate_snapshot(&exported).unwrap();
    import_into_pool(&target, &records).await.unwrap();
    let actual: String =
      sqlx::query_scalar("SELECT single FROM main.HardChallenge").fetch_one(&target).await.unwrap();
    let elapsed = actual.split_once("\"second\":").unwrap().1.split([',', '}']).next().unwrap();
    assert_eq!(elapsed.parse::<f64>().unwrap(), seconds.parse::<f64>().unwrap());
    assert!(actual.contains("\"type\":\"0\""));
    assert_legacy_retained(&source, &TABLES[3], &challenge).await;
  });
}

/// v3 省略并不接受显式 null、坏类型、未知字段、阵容外链或缺项的战斗角色。
/// @since Beta v0.14.2
#[test]
fn snapshot_v3_still_rejects_invalid_nested_fields() {
  let mut root: Value = serde_json::from_str(&snapshot(vec![], vec![], vec![], vec![])).unwrap();
  root["version"] = json!(3);
  for (table, column, pointer, key, value) in [
    (1, "damageRank", "/0", "star", Some(Value::Null)),
    (1, "damageRank", "/0", "star", Some(json!(6))),
    (1, "damageRank", "/0", "extra", Some(json!(1))),
    (1, "floors", "/0/levels/0/upBattle/characters/0", "star", None),
    (2, "stat", "", "coin_num", Some(Value::Null)),
    (2, "stat", "", "coin_num", Some(json!("0"))),
    (2, "detail", "/detail_stat", "medal_num", None),
    (2, "detail", "/fight_statisic/max_damage_avatar", "avatar_icon", Some(Value::Null)),
    (
      2,
      "detail",
      "/fight_statisic/max_damage_avatar",
      "avatar_icon",
      Some(json!("https://example.invalid/a.png")),
    ),
    (2, "detail", "/rounds_data/0/choice_cards/0", "id", None),
    (2, "detail", "/rounds_data/0/choice_cards/0", "desc", Some(json!("<img src=x>"))),
    (2, "detail", "/rounds_data/0/choice_cards/0", "desc", Some(Value::Null)),
    (2, "detail", "/rounds_data/0/choice_cards/0", "is_enhanced", Some(json!(1))),
    (2, "detail", "/rounds_data/0/choice_cards/0", "extra", Some(json!(1))),
    (2, "detail", "", "detail_stat", Some(json!([]))),
    (2, "detail", "/rounds_data/0", "finish_date_time", Some(json!(false))),
    (2, "detail", "/rounds_data/0", "splendour_buff", Some(json!({}))),
    (2, "detail", "/rounds_data/0/buffs/0", "level_effect", Some(json!({}))),
    (2, "detail", "/rounds_data/0/buffs/0", "level_effect", Some(json!([{}]))),
    (2, "detail", "/rounds_data/0/buffs/0/level_effect/0", "desc", Some(json!("<img src=x>"))),
    (2, "detail", "/rounds_data/0/splendour_buff/buffs/0", "level_effect", Some(json!([{}]))),
    (2, "detail", "/rounds_data/0/splendour_buff/buffs/0", "level", None),
    (2, "detail", "", "lineup_link", Some(json!("https://example.invalid/lineup"))),
    (3, "single", "/best", "second", Some(json!(1_000_000.5))),
    (3, "single", "/best", "difficulty", Some(json!(5.5))),
    (3, "single", "/challenge/0/best_avatar/0", "side_icon", None),
    (3, "single", "/challenge/0/best_avatar/0", "side_icon", Some(Value::Null)),
    (3, "blings", "/0", "side_icon", Some(json!(1))),
    (3, "blings", "/0", "side_icon", Some(json!("https://example.invalid/a.png"))),
  ] {
    let mut row = match table {
      1 => abyss("123456789", 1),
      2 => combat("123456789", 1),
      _ => challenge("123456789", 1, "一期"),
    };
    let mut info = parse_nested(&row[column]).unwrap();
    if pointer == "/fight_statisic/max_damage_avatar" {
      *info.pointer_mut(pointer).unwrap() = json!({"avatar_id":10001,"value":12});
    }
    let obj = info.pointer_mut(pointer).unwrap().as_object_mut().unwrap();
    if let Some(value) = value {
      obj.insert(key.into(), value);
    } else {
      obj.remove(key).unwrap();
    }
    row[column] = json!(info.to_string());
    let table = TABLES[table].name;
    root["tables"][table] = json!([row]);
    let error = validate_snapshot(&root.to_string()).unwrap_err();
    if key == "lineup_link" {
      assert_eq!(error, UNSUPPORTED_LINEUP);
    } else {
      assert!(
        error.starts_with(&format!("SYNC_INVALID：{table}.{column}")),
        "{column}{pointer}/{key}: {error}"
      );
    }
    root["tables"][table] = json!([]);
  }
}

/// 深渊的上半与下半都保留怪物名称和等级，仅补缺失的图标。
/// @since Beta v0.14.2
#[test]
fn legacy_local_abyss_without_monster_icons_roundtrips() {
  tauri::async_runtime::block_on(async {
    let mut legacy = abyss("123456789", 1);
    let mut floors = parse_nested(&legacy["floors"]).unwrap();
    let level = floors[0]["levels"][0].as_object_mut().unwrap();
    let mut battle = level["upBattle"].clone();
    battle["monsters"].as_array_mut().unwrap().push(json!({"name":"无图怪物","level":95}));
    level.insert("upBattle".into(), battle.clone());
    level.insert("downBattle".into(), battle);
    legacy["floors"] = json!(floors.to_string());
    for name in ["upBattle", "downBattle"] {
      floors[0]["levels"][0][name]["monsters"][1]["icon"] = json!("/UI/app/empty.webp");
    }
    let mut expected = legacy.clone();
    expected["floors"] = json!(floors.to_string());
    assert_legacy_roundtrip(1, &legacy, &expected).await;
  });
}

/// 缺日历字段的剧诗保持缺失；时间数字只转换为等价文本，现有日期仍原样保留。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_round_without_calendar_date_roundtrips() {
  tauri::async_runtime::block_on(async {
    let mut legacy = combat("123456789", 1);
    let mut detail = parse_nested(&legacy["detail"]).unwrap();
    let mut round = detail["rounds_data"][0].as_object().unwrap().clone();
    round.remove("finish_date_time");
    round.insert("finish_time".into(), json!(1709251199));
    detail["rounds_data"].as_array_mut().unwrap().push(json!(round));
    legacy["detail"] = json!(detail.to_string());
    detail["rounds_data"][1]["finish_time"] = json!("1709251199");
    let mut expected = legacy.clone();
    expected["detail"] = json!(detail.to_string());
    assert_legacy_roundtrip(2, &legacy, &expected).await;
  });
}

/// 不把超出同步日历范围的时间或显式无效的日期伪装成合法记录。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_invalid_finish_date_still_blocks_export() {
  tauri::async_runtime::block_on(async {
    for (time, date) in
      [("253402300800", None), ("253402300800", Some(Value::Null)), ("1709251199", Some(json!({})))]
    {
      let mut row = combat("123456789", 1);
      let mut detail = parse_nested(&row["detail"]).unwrap();
      let round = detail["rounds_data"][0].as_object_mut().unwrap();
      round.insert("finish_time".into(), json!(time));
      round.remove("finish_date_time");
      if let Some(date) = date {
        round.insert("finish_date_time".into(), date);
      }
      row["detail"] = json!(detail.to_string());
      let source = pool().await;
      seed_legacy_local(&source, &TABLES[2], &row).await;
      let error = export_from_pool(&source).await.unwrap_err();
      assert!(error.starts_with("SYNC_INVALID：RoleCombat.detail"));
      assert_legacy_retained(&source, &TABLES[2], &row).await;
    }
  });
}

/// 已有日历字段继续按原数字文本和日期范围校验，不额外要求 UTC 可转换。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_existing_date_keeps_timestamp_range() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let mut row = combat("123456789", 1);
    let mut detail = parse_nested(&row["detail"]).unwrap();
    detail["rounds_data"][0]["finish_time"] = json!("253402300800");
    row["detail"] = json!(detail.to_string());
    seed_legacy_local(&source, &TABLES[2], &row).await;
    let exported = export_from_pool(&source).await.unwrap();
    assert!(validate_snapshot(&exported).is_ok());
    assert_legacy_retained(&source, &TABLES[2], &row).await;
  });
}

/// 剧诗敌人与深渊怪物一样允许胡桃导入省略图标；不改写其他字段。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_enemy_without_icon_roundtrips() {
  tauri::async_runtime::block_on(async {
    let mut legacy = combat("123456789", 1);
    let mut detail = parse_nested(&legacy["detail"]).unwrap();
    let enemy = &mut detail["rounds_data"][0]["enemies"][0];
    enemy.as_object_mut().unwrap().remove("icon");
    legacy["detail"] = json!(detail.to_string());
    detail["rounds_data"][0]["enemies"][0]["icon"] = json!("/UI/app/empty.webp");
    let mut expected = legacy.clone();
    expected["detail"] = json!(detail.to_string());
    assert_legacy_roundtrip(2, &legacy, &expected).await;
  });
}

/// 验证指定的角色列表缺省图标时，整包仍能拉取，已存在的图标不变。
/// @since Beta v0.14.2
async fn assert_combat_avatar_image_roundtrip(avatars_path: &str) {
  let mut legacy = combat("123456789", 1);
  let mut detail = parse_nested(&legacy["detail"]).unwrap();
  let avatar = detail["rounds_data"][0]["avatars"][0].clone();
  let mut missing = avatar.clone();
  missing.as_object_mut().unwrap().remove("image");
  let mut blank = avatar.clone();
  blank["avatar_id"] = json!(10002);
  blank["image"] = json!("");
  let mut present = avatar;
  present["avatar_id"] = json!(10003);
  *detail.pointer_mut(avatars_path).unwrap() = json!([missing, blank, present]);
  legacy["detail"] = json!(detail.to_string());

  detail.pointer_mut(avatars_path).unwrap()[0]["image"] = json!("/UI/app/empty.webp");
  let mut expected = legacy.clone();
  expected["detail"] = json!(detail.to_string());
  assert_legacy_roundtrip(2, &legacy, &expected).await;
}

/// 胡桃导入允许备用角色省略图标，固定同步格式也允许该字段缺省。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_backup_avatars_without_image_roundtrip() {
  tauri::async_runtime::block_on(assert_combat_avatar_image_roundtrip("/backup_avatars"));
}

/// 胡桃导入也允许回合上场角色省略图标。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_round_avatars_without_image_roundtrip() {
  tauri::async_runtime::block_on(assert_combat_avatar_image_roundtrip("/rounds_data/0/avatars"));
}

/// 日期缺失与显式日期是不同业务形状；双方都缺失或显式日期相同才判为相同。
/// @since Beta v0.14.2
#[test]
fn legacy_local_combat_date_presence_is_significant() {
  tauri::async_runtime::block_on(async {
    let target = pool().await;
    let original = combat("123456789", 1);
    seed_legacy_local(&target, &TABLES[2], &original).await;
    let records =
      validate_snapshot(&snapshot(vec![], vec![], vec![original.clone()], vec![])).unwrap();
    let stats = import_into_pool(&target, &records).await.unwrap();
    assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (1, 0));

    let mut different = original.clone();
    let mut detail = parse_nested(&different["detail"]).unwrap();
    detail["rounds_data"][0]["finish_date_time"] =
      json!({"year":2026,"month":1,"day":1,"hour":15,"minute":6,"second":40});
    different["detail"] = json!(detail.to_string());
    let records = validate_snapshot(&snapshot(vec![], vec![], vec![different], vec![])).unwrap();
    let stats = import_into_pool(&target, &records).await.unwrap();
    assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (0, 1));

    let missing_target = pool().await;
    let mut missing_local = original.clone();
    let mut missing_detail = parse_nested(&missing_local["detail"]).unwrap();
    missing_detail["rounds_data"][0].as_object_mut().unwrap().remove("finish_date_time");
    missing_local["detail"] = json!(missing_detail.to_string());
    seed_legacy_local(&missing_target, &TABLES[2], &missing_local).await;
    let explicit =
      validate_snapshot(&snapshot(vec![], vec![], vec![original.clone()], vec![])).unwrap();
    let stats = import_into_pool(&missing_target, &explicit).await.unwrap();
    assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (0, 1));
    let absent = validate_snapshot(&snapshot(vec![], vec![], vec![missing_local], vec![])).unwrap();
    let stats = import_into_pool(&missing_target, &absent).await.unwrap();
    assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (1, 0));
    assert_legacy_retained(&target, &TABLES[2], &original).await;
  });
}

/// 旧写入器把空字段写成字面 "null"；现代缺省和这类本机行应判为相同。
/// @since Beta v0.14.2
#[test]
fn legacy_storage_projection_accepts_historical_wish_null_text() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let table = &TABLES[0];
    let mut canonical = gacha("100", "123456789", "冷刃");
    for field in ["itemId", "type", "rank"] {
      canonical[field] = Value::Null;
    }
    let mut legacy = canonical.clone();
    for field in ["itemId", "type", "rank", "count"] {
      legacy[field] = json!("null");
    }
    assert!(validate_snapshot(&snapshot(vec![legacy.clone()], vec![], vec![], vec![])).is_err());
    seed_legacy_local(&db, table, &legacy).await;
    let expected = snapshot(vec![canonical], vec![], vec![], vec![]);
    assert_eq!(export_from_pool(&db).await.unwrap(), expected);
    let stats = import_into_pool(&db, &validate_snapshot(&expected).unwrap()).await.unwrap();
    assert_eq!((stats.gacha_records.identical, stats.gacha_records.conflicts), (1, 0));
    assert!(stats.conflict_details.is_empty());
    assert_legacy_retained(&db, table, &legacy).await;

    let invalid = pool().await;
    legacy["count"] = json!("NULL");
    seed_legacy_local(&invalid, table, &legacy).await;
    assert!(
      export_from_pool(&invalid).await.unwrap_err().starts_with("SYNC_INVALID：GachaRecords.count")
    );
  });
}

/// 当前页面把无上下半战斗或怪物列表的 null 与省略视为同一显示状态，不丢失跳层信息。
/// @since Beta v0.14.2
#[test]
fn legacy_storage_projection_projects_only_absent_optional_abyss_details() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let table = &TABLES[1];
    let mut canonical = abyss("123456789", 1);
    canonical["skippedFloor"] = json!("09-10");
    let mut floors = parse_nested(&canonical["floors"]).unwrap();
    let mut other_floor = floors[0].clone();
    other_floor["id"] = json!(11);
    floors.as_array_mut().unwrap().push(other_floor);
    let level = floors[0]["levels"][0].as_object_mut().unwrap();
    let mut down = level.remove("upBattle").unwrap();
    down.as_object_mut().unwrap().remove("monsters");
    level.insert("downBattle".into(), down);
    canonical["floors"] = json!(floors.to_string());
    floors[0]["levels"][0]["upBattle"] = Value::Null;
    floors[0]["levels"][0]["downBattle"]["monsters"] = Value::Null;
    let mut legacy = canonical.clone();
    legacy["floors"] = json!(floors.to_string());
    assert!(validate_snapshot(&snapshot(vec![], vec![legacy.clone()], vec![], vec![])).is_err());
    seed_legacy_local(&db, table, &legacy).await;
    let expected = snapshot(vec![], vec![canonical], vec![], vec![]);
    assert_eq!(export_from_pool(&db).await.unwrap(), expected);
    let stats = import_into_pool(&db, &validate_snapshot(&expected).unwrap()).await.unwrap();
    assert_eq!((stats.spiral_abyss.identical, stats.spiral_abyss.conflicts), (1, 0));
    assert!(stats.conflict_details.is_empty());
    assert_legacy_retained(&db, table, &legacy).await;
  });
}

/// 当前剧诗最短用时面板保留历史 null；显式空列表与 null 仍分别有效。
/// @since Beta v0.14.2
#[test]
fn legacy_storage_projection_handles_an_absent_combat_team() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let table = &TABLES[2];
    let mut legacy = combat("123456789", 1);
    let mut detail = parse_nested(&legacy["detail"]).unwrap();
    detail["fight_statisic"]["shortest_avatar_list"] = Value::Null;
    legacy["detail"] = json!(detail.to_string());
    assert!(validate_snapshot(&snapshot(vec![], vec![], vec![legacy.clone()], vec![])).is_ok());
    seed_legacy_local(&db, table, &legacy).await;
    let expected = snapshot(vec![], vec![], vec![legacy.clone()], vec![]);
    assert_eq!(export_from_pool(&db).await.unwrap(), expected);
    let stats = import_into_pool(&db, &validate_snapshot(&expected).unwrap()).await.unwrap();
    assert_eq!((stats.role_combat.identical, stats.role_combat.conflicts), (1, 0));
    assert!(stats.conflict_details.is_empty());
    assert_legacy_retained(&db, table, &legacy).await;
  });
}

/// 危战页面和备份只要求业务字段存在；允许本机有额外数据，但不把它发到 DAV。
/// @since Beta v0.14.2
#[test]
fn legacy_storage_projection_limits_challenge_objects_to_sync_fields() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let table = &TABLES[3];
    let mut canonical = challenge("123456789", 1, "兼容期次");
    let mut mp = parse_nested(&canonical["single"]).unwrap();
    canonical["mp"] = json!(mp.to_string());
    let mut blings = parse_nested(&canonical["blings"]).unwrap();
    let unlisted = json!({"cookie":"PRIVATE_SENTINEL","link":"https://example.invalid/token"});
    mp["client_revision"] = json!(1);
    mp["best"]["extra"] = unlisted.clone();
    mp["challenge"][0]["extra"] = unlisted.clone();
    mp["challenge"][0]["teams"][0]["extra"] = unlisted.clone();
    mp["challenge"][0]["best_avatar"][0]["extra"] = unlisted.clone();
    mp["challenge"][0]["monster"]["extra"] = unlisted.clone();
    mp["challenge"][0]["monster"]["tags"][0]["extra"] = unlisted.clone();
    blings[0]["extra"] = unlisted;
    let mut legacy = canonical.clone();
    legacy["mp"] = json!(mp.to_string());
    legacy["blings"] = json!(blings.to_string());
    let untrusted = snapshot(vec![], vec![], vec![], vec![legacy.clone()]);
    assert!(
      validate_snapshot(&untrusted).unwrap_err().starts_with("SYNC_INVALID：HardChallenge.mp")
    );
    seed_legacy_local(&source, table, &legacy).await;
    let expected = snapshot(vec![], vec![], vec![], vec![canonical.clone()]);
    let exported = export_from_pool(&source).await.unwrap();
    assert_eq!(exported, expected);
    assert!(!exported.contains("PRIVATE_SENTINEL"));
    let records = validate_snapshot(&exported).unwrap();
    assert_eq!(import_into_pool(&target, &records).await.unwrap().hard_challenge.inserted, 1);
    let stats = import_into_pool(&source, &records).await.unwrap();
    assert_eq!((stats.hard_challenge.identical, stats.hard_challenge.conflicts), (1, 0));
    assert!(stats.conflict_details.is_empty());
    let mut changed = parse_nested(&canonical["mp"]).unwrap();
    changed["challenge"][0]["second"] = json!(13);
    canonical["mp"] = json!(changed.to_string());
    let changed = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![canonical])).unwrap();
    let stats = serde_json::to_value(import_into_pool(&source, &changed).await.unwrap()).unwrap();
    assert_eq!(stats["hardChallenge"]["conflicts"], json!(1));
    assert_eq!(stats["conflictDetails"][0]["changes"], json!([{"field":"mp"}]));
    assert_legacy_retained(&source, table, &legacy).await;
  });
}

/// 单人和联机中的数字 DPS 使用同步文本表示，不改本机行或现有文本。
/// @since Beta v0.14.2
#[test]
fn legacy_challenge_numeric_dps_exports_as_text_without_rewriting_source() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let mut row = challenge("123456789", 1, "历史一期");
    let mut single = parse_nested(&row["single"]).unwrap();
    let mut mp = single.clone();
    single["challenge"][0]["best_avatar"][0]["dps"] = json!(1234567);
    let avatars = mp["challenge"][0]["best_avatar"].as_array_mut().unwrap();
    avatars[0]["dps"] = json!(45.125);
    let mut text = avatars[0].clone();
    text["type"] = json!(2);
    text["dps"] = json!("001.2500");
    avatars.push(text);
    for value in [json!(1.0), json!(-0.0), json!(9_007_199_254_740_993_u64)] {
      let mut avatar = avatars[0].clone();
      avatar["dps"] = value;
      avatars.push(avatar);
    }
    row["single"] = json!(single.to_string());
    row["mp"] = json!(mp.to_string());
    assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row.clone()])).is_err());

    let table = &TABLES[3];
    let mut tx = source.begin().await.unwrap();
    let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
    insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
    tx.commit().await.unwrap();

    let exported = export_from_pool(&source).await.unwrap();
    let mut canonical = row.clone();
    single["challenge"][0]["best_avatar"][0]["dps"] = json!("1234567");
    mp["challenge"][0]["best_avatar"][0]["dps"] = json!("45.125");
    mp["challenge"][0]["best_avatar"][2]["dps"] = json!("1");
    mp["challenge"][0]["best_avatar"][3]["dps"] = json!("0");
    mp["challenge"][0]["best_avatar"][4]["dps"] = json!("9007199254740993");
    canonical["single"] = json!(single.to_string());
    canonical["mp"] = json!(mp.to_string());
    assert_eq!(exported, snapshot(vec![], vec![], vec![], vec![canonical.clone()]));
    let valid = validate_snapshot(&exported).unwrap();
    let remote = import_into_pool(&target, &valid).await.unwrap().hard_challenge;
    assert_eq!((remote.inserted, remote.identical, remote.conflicts), (1, 0, 0));
    let local = import_into_pool(&source, &valid).await.unwrap();
    assert_eq!(local.hard_challenge.identical, 1);
    assert!(local.conflict_details.is_empty());
    single["best"]["second"] = json!(13);
    canonical["single"] = json!(single.to_string());
    let actual = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![canonical])).unwrap();
    let result = serde_json::to_value(import_into_pool(&source, &actual).await.unwrap()).unwrap();
    assert_eq!(result["hardChallenge"]["conflicts"], json!(1));
    assert_eq!(result["conflictDetails"][0]["changes"], json!([{"field":"single"}]));
    let mut tx = source.begin().await.unwrap();
    let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
    let row = row.as_object().unwrap();
    assert_eq!(existing_row(&mut tx, table, &projection, row).await.unwrap().as_ref(), Some(row));
  });
}

/// 布尔、对象、空值和缺字段不是可转换的历史数值；其他字段仍使用原校验。
/// @since Beta v0.14.2
#[test]
fn legacy_challenge_dps_does_not_bypass_other_validation() {
  let table = &TABLES[3];
  for unsupported in [Some(Value::Null), Some(json!(true)), Some(json!({"value": 7})), None] {
    let mut row = challenge("123456789", 1, "历史一期");
    let mut mp = parse_nested(&row["single"]).unwrap();
    let avatar = mp["challenge"][0]["best_avatar"][0].as_object_mut().unwrap();
    match unsupported {
      Some(value) => {
        avatar.insert("dps".into(), value);
      }
      None => {
        avatar.remove("dps");
      }
    }
    row["mp"] = json!(mp.to_string());
    normalize_export_record(table, row.as_object_mut().unwrap()).unwrap();
    let error = validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).unwrap_err();
    assert!(error.starts_with("SYNC_INVALID：HardChallenge.mp"));
  }

  let mut row = challenge("123456789", 1, "历史一期");
  let mut mp = parse_nested(&row["single"]).unwrap();
  mp["challenge"][0]["best_avatar"][0]["dps"] = json!(42);
  mp["challenge"][0]["best_avatar"][0]["type"] = json!(99);
  row["mp"] = json!(mp.to_string());
  normalize_export_record(table, row.as_object_mut().unwrap()).unwrap();
  assert!(validate_snapshot(&snapshot(vec![], vec![], vec![], vec![row])).is_err());
}

/// 历史缺失摘要与显式 null 构成详情差异；标量变化同时保留两项冲突。
/// @since Beta v0.14.2
#[test]
fn legacy_combat_fight_can_export_missing_summaries_without_rewriting_source() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let mut canonical = combat("123456789", 1);
    let mut full_detail = parse_nested(&canonical["detail"]).unwrap();
    full_detail["fight_statisic"]["max_damage_avatar"] =
      json!({"avatar_id": 10001, "avatar_icon": "", "value": "123456", "rarity": 5});
    full_detail["fight_statisic"]["shortest_avatar_list"] =
      json!([{"avatar_id": 10001, "avatar_icon": "", "value": 42}]);
    full_detail["fight_statisic"]["total_use_time"] = json!(124);
    full_detail["fight_statisic"]["is_show_battle_stats"] = json!(true);
    canonical["detail"] = json!(full_detail.to_string());

    let mut legacy = canonical.clone();
    full_detail["fight_statisic"].as_object_mut().unwrap().remove("max_defeat_avatar");
    legacy["detail"] = json!(full_detail.to_string());
    let mut empty_legacy = combat("123456789", 2);
    let mut empty_detail = parse_nested(&empty_legacy["detail"]).unwrap();
    empty_detail["fight_statisic"] = json!({"total_use_time":0,"is_show_battle_stats":false});
    empty_legacy["detail"] = json!(empty_detail.to_string());
    let legacy_snapshot =
      snapshot(vec![], vec![], vec![legacy.clone(), empty_legacy.clone()], vec![]);
    assert!(validate_snapshot(&legacy_snapshot).is_ok());

    let table = &TABLES[2];
    let mut tx = source.begin().await.unwrap();
    let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
    for row in [&legacy, &empty_legacy] {
      insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
    }
    tx.commit().await.unwrap();

    let exported = export_from_pool(&source).await.unwrap();
    assert_eq!(exported, legacy_snapshot);
    let validated = validate_snapshot(&exported).unwrap();
    assert_eq!(import_into_pool(&target, &validated).await.unwrap().role_combat.inserted, 2);
    let report = import_into_pool(&source, &validated).await.unwrap();
    assert_eq!(report.role_combat.identical, 2);
    assert!(report.conflict_details.is_empty());
    let detail_only =
      validate_snapshot(&snapshot(vec![], vec![], vec![canonical.clone()], vec![])).unwrap();
    let detail_result =
      serde_json::to_value(import_into_pool(&source, &detail_only).await.unwrap()).unwrap();
    assert_eq!(detail_result["roleCombat"]["conflicts"], json!(1));
    assert_eq!(detail_result["conflictDetails"][0]["changes"], json!([{"field":"detail"}]));
    canonical["hasDetailData"] = json!(0);
    let actual = validate_snapshot(&snapshot(vec![], vec![], vec![canonical], vec![])).unwrap();
    let result = serde_json::to_value(import_into_pool(&source, &actual).await.unwrap()).unwrap();
    assert_eq!(result["roleCombat"]["conflicts"], json!(1));
    assert_eq!(
      result["conflictDetails"][0]["changes"],
      json!([
        {"field":"hasDetailData","values":{"local":true,"snapshot":false}},
        {"field":"detail"}
      ])
    );
    let mut tx = source.begin().await.unwrap();
    let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
    for row in [&legacy, &empty_legacy] {
      let row = row.as_object().unwrap();
      assert_eq!(existing_row(&mut tx, table, &projection, row).await.unwrap().as_ref(), Some(row));
    }
  });
}

/// 缺整个详情、缺必要统计、已存在的不合法值都不能被补空掩盖。
/// @since Beta v0.14.2
#[test]
fn legacy_combat_fight_does_not_mask_invalid_values_or_missing_required_fields() {
  for invalid in [
    Value::Null,
    json!({"is_show_battle_stats": true}),
    json!({"total_use_time": 124}),
    json!({"total_use_time": 124, "is_show_battle_stats": true, "max_defeat_avatar": 7}),
    json!({"total_use_time": 124, "is_show_battle_stats": true, "shortest_avatar_list": false}),
    json!({"total_use_time": 124, "is_show_battle_stats": true, "unknown_stat": 0}),
  ] {
    let mut row = combat("123456789", 1);
    let mut detail = parse_nested(&row["detail"]).unwrap();
    detail["fight_statisic"] = invalid;
    row["detail"] = json!(detail.to_string());
    normalize_export_record(&TABLES[2], row.as_object_mut().unwrap()).unwrap();
    let normalized = snapshot(vec![], vec![], vec![row], vec![]);
    assert!(
      validate_snapshot(&normalized).unwrap_err().starts_with("SYNC_INVALID：RoleCombat.detail")
    );
  }
}

/// 旧字段和图片只在内存中规范，同一批原始业务记录拉取后不报冲突或改库。
/// @since Beta v0.14.2
#[test]
fn legacy_export_normalizes_images_and_missing_fields_without_changing_source() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let unlisted = "https://unlisted.example/art.png?key=LOCAL_IMAGE_SENTINEL";
    let placeholder = "/UI/app/empty.webp";
    let mut abyss_row = abyss("123456789", 1);
    let mut floors = parse_nested(&abyss_row["floors"]).unwrap();
    floors[0]["levels"][0]["upBattle"]["monsters"][0]["icon"] = json!(unlisted);
    abyss_row["floors"] = json!(floors.to_string());

    let mut combat_row = combat("123456789", 1);
    let mut combat_detail = parse_nested(&combat_row["detail"]).unwrap();
    let original_avatar = combat_detail["rounds_data"][0]["avatars"][0].clone();
    combat_detail["backup_avatars"] = json!([original_avatar]);
    combat_detail["rounds_data"][0]["avatars"][0]["image"] = Value::Null;
    combat_detail.as_object_mut().unwrap().remove("lineup_link");
    combat_row["detail"] = json!(combat_detail.to_string());

    let mut challenge_row = challenge("123456789", 1, "历史危战");
    let mut single = parse_nested(&challenge_row["single"]).unwrap();
    single["best"] = Value::Null;
    challenge_row["single"] = json!(single.to_string());
    let mp = json!({"best":{"difficulty":6,"second":42,"icon":unlisted},
        "has_data":true,"challenge":[]});
    challenge_row["mp"] = json!(mp.to_string());

    let raw = snapshot(
      vec![],
      vec![abyss_row.clone()],
      vec![combat_row.clone()],
      vec![challenge_row.clone()],
    );
    assert!(validate_snapshot(&raw).is_err());
    let mut tx = source.begin().await.unwrap();
    for (table, row) in TABLES.iter().skip(1).zip([&abyss_row, &combat_row, &challenge_row]) {
      let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
      insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
    }
    tx.commit().await.unwrap();

    let exported = export_from_pool(&source).await.unwrap();
    assert!(!exported.contains("LOCAL_IMAGE_SENTINEL"));
    let records = validate_snapshot(&exported).unwrap();
    let mut expected_floors = floors;
    expected_floors[0]["levels"][0]["upBattle"]["monsters"][0]["icon"] = json!(placeholder);
    assert_eq!(parse_nested(&records[1][0]["floors"]).unwrap(), expected_floors);
    let mut expected_combat = combat_detail;
    expected_combat["rounds_data"][0]["avatars"][0]["image"] = json!(placeholder);
    expected_combat["lineup_link"] = json!("");
    assert_eq!(parse_nested(&records[2][0]["detail"]).unwrap(), expected_combat);
    assert_eq!(parse_nested(&records[3][0]["single"]).unwrap(), single);
    let mut expected_mp = mp;
    expected_mp["best"]["icon"] = json!(placeholder);
    assert_eq!(parse_nested(&records[3][0]["mp"]).unwrap(), expected_mp);

    let destination = pool().await;
    let inserted = import_into_pool(&destination, &records).await.unwrap();
    assert_eq!(inserted.spiral_abyss.inserted, 1);
    assert_eq!(inserted.role_combat.inserted, 1);
    assert_eq!(inserted.hard_challenge.inserted, 1);
    let again = import_into_pool(&destination, &records).await.unwrap();
    assert_eq!(again.spiral_abyss.identical, 1);
    assert_eq!(again.role_combat.identical, 1);
    assert_eq!(again.hard_challenge.identical, 1);

    let unchanged = import_into_pool(&source, &records).await.unwrap();
    let stats = [unchanged.spiral_abyss, unchanged.role_combat, unchanged.hard_challenge];
    for table in stats {
      assert_eq!(table.identical, 1);
      assert_eq!(table.inserted, 0);
      assert_eq!(table.conflicts, 0);
    }

    let mut tx = source.begin().await.unwrap();
    for (table, row) in TABLES.iter().skip(1).zip([&abyss_row, &combat_row, &challenge_row]) {
      let before = row.as_object().unwrap();
      let projection = check_schema(&mut tx, table, SchemaUse::Export).await.unwrap();
      assert_eq!(
        existing_row(&mut tx, table, &projection, before).await.unwrap().as_ref(),
        Some(before)
      );
    }
  });
}

/// 实库旧剧诗的缺月谕字段、数字时间与词条详情都保留业务语义。
/// @since Beta v0.14.2
#[test]
fn historical_combat_rounds_and_effect_links_are_supported() {
  let mut row = combat("123456789", 1);
  let mut old_stat = stat();
  old_stat.as_object_mut().unwrap().remove("tarot_finished_cnt");
  row["stat"] = json!(old_stat.to_string());
  let mut detail = parse_nested(&row["detail"]).unwrap();
  detail["detail_stat"] = old_stat;
  let round = detail["rounds_data"][0].as_object_mut().unwrap();
  round.remove("is_tarot");
  round.remove("tarot_serial_no");
  round.insert("finish_time".into(), json!(1767280000));
  let effect = json!({"icon":"", "name":"词条测试",
      "desc":"<color=#3399CC>{LINK#N123}保留文本{/LINK}</color>",
      "links":{"123":{"id":123,"name":"说明","desc":"<color=#123456>解释</color>"}}});
  detail["rounds_data"][0]["splendour_buff"]["buffs"][0]["level_effect"] = json!([effect.clone()]);
  row["detail"] = json!(detail.to_string());
  normalize_export_record(&TABLES[2], row.as_object_mut().unwrap()).unwrap();
  assert!(validate_snapshot(&snapshot(vec![], vec![], vec![row.clone()], vec![])).is_ok());
  assert!(parse_nested(&row["stat"]).unwrap().get("tarot_finished_cnt").is_none());
  let normalized = parse_nested(&row["detail"]).unwrap();
  assert!(normalized["detail_stat"].get("tarot_finished_cnt").is_none());
  assert!(normalized["rounds_data"][0].get("is_tarot").is_none());
  assert!(normalized["rounds_data"][0].get("tarot_serial_no").is_none());
  assert_eq!(normalized["rounds_data"][0]["finish_time"], json!("1767280000"));
  assert_eq!(normalized["rounds_data"][0]["splendour_buff"]["buffs"][0]["level_effect"][0], effect);

  let mut invalid = effect;
  invalid["links"]["123"]["url"] = json!("https://example.invalid/private");
  assert!(!combat_effect(&invalid));
  invalid["links"]["123"].as_object_mut().unwrap().remove("url");
  invalid["links"]["123"]["desc"] = json!("<img src=x onerror=alert(1)>");
  assert!(!combat_effect(&invalid));
  for text in [
    "{LINK#https://example.invalid}test{/LINK}",
    "{LINK#N123}unclosed",
    "{/LINK}",
    "{LINK#N123}<img src=x>{/LINK}",
  ] {
    assert!(!marked_game_text(&json!(text), false));
    assert!(!marked_game_text(&json!(text), true));
  }
  assert!(marked_game_text(&json!("{LINK#N123}D's{/LINK}"), false));
  assert!(marked_game_text(&json!("{LINK#N123}D's{/LINK}"), true));
  // 正式 API 用 -1 标记非月谕回合，不可将其当成无效负数或改写为成绩。
  let mut round = normalized["rounds_data"][0].clone();
  round["is_tarot"] = json!(false);
  round["tarot_serial_no"] = json!(-1);
  assert!(combat_round(&round));
  round["is_tarot"] = json!(true);
  assert!(!combat_round(&round));
  round["is_tarot"] = json!(false);
  round["tarot_serial_no"] = json!(-2);
  assert!(!combat_round(&round));
  let mut tarot_stat = stat();
  tarot_stat["difficulty_id"] = json!(5);
  tarot_stat.as_object_mut().unwrap().remove("tarot_finished_cnt");
  assert!(!combat_stat(&tarot_stat));
  let mut integer_float_stat = stat();
  integer_float_stat["difficulty_id"] = json!(1.0);
  assert!(combat_stat(&integer_float_stat));
  let mut integer_float_detail = parse_nested(&combat("123456789", 2)["detail"]).unwrap();
  integer_float_detail["detail_stat"]["difficulty_id"] = json!(1.0);
  assert!(combat_detail(&integer_float_detail, &stat()));
  let mut missing_tarot_round = combat("123456789", 2);
  let mut detail = parse_nested(&missing_tarot_round["detail"]).unwrap();
  detail["detail_stat"]["difficulty_id"] = json!(5);
  let round = detail["rounds_data"][0].as_object_mut().unwrap();
  round.remove("is_tarot");
  round.remove("tarot_serial_no");
  missing_tarot_round["detail"] = json!(detail.to_string());
  normalize_export_record(&TABLES[2], missing_tarot_round.as_object_mut().unwrap()).unwrap();
  let detail = parse_nested(&missing_tarot_round["detail"]).unwrap();
  assert!(detail["rounds_data"][0].get("is_tarot").is_none());
  assert!(!combat_detail(&detail, &stat()));
}

/// 历史剧诗与危战业务字段从源库到 wire 再到目标库都保持缺失，不写入推导默认值。
/// @since Beta v0.14.2
#[test]
fn historical_business_field_absence_survives_export_and_import() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let target = pool().await;
    let mut combat_row = combat("123456789", 1);
    let mut stat = parse_nested(&combat_row["stat"]).unwrap();
    stat.as_object_mut().unwrap().remove("tarot_finished_cnt");
    combat_row["stat"] = json!(stat.to_string());
    let mut detail = parse_nested(&combat_row["detail"]).unwrap();
    detail["detail_stat"].as_object_mut().unwrap().remove("tarot_finished_cnt");
    let round = detail["rounds_data"][0].as_object_mut().unwrap();
    round.remove("is_tarot");
    round.remove("tarot_serial_no");
    round.remove("finish_date_time");
    let fight = detail["fight_statisic"].as_object_mut().unwrap();
    for field in COMBAT_FIGHT_SUMMARIES {
      fight.remove(field);
    }
    fight.remove("shortest_avatar_list");
    combat_row["detail"] = json!(detail.to_string());

    let mut challenge_row = challenge("123456789", 1, "历史危战");
    let mut single = parse_nested(&challenge_row["single"]).unwrap();
    single["best"] = Value::Null;
    challenge_row["single"] = json!(single.to_string());

    seed_legacy_local(&source, &TABLES[2], &combat_row).await;
    seed_legacy_local(&source, &TABLES[3], &challenge_row).await;
    let wire = export_from_pool(&source).await.unwrap();
    let root: Value = serde_json::from_str(&wire).unwrap();
    let wire_stat: Value =
      serde_json::from_str(root["tables"]["RoleCombat"][0]["stat"].as_str().unwrap()).unwrap();
    let wire_detail: Value =
      serde_json::from_str(root["tables"]["RoleCombat"][0]["detail"].as_str().unwrap()).unwrap();
    let wire_single: Value =
      serde_json::from_str(root["tables"]["HardChallenge"][0]["single"].as_str().unwrap()).unwrap();
    assert!(wire_stat.get("tarot_finished_cnt").is_none());
    assert!(wire_detail["detail_stat"].get("tarot_finished_cnt").is_none());
    assert!(wire_detail["rounds_data"][0].get("is_tarot").is_none());
    assert!(wire_detail["rounds_data"][0].get("tarot_serial_no").is_none());
    assert!(wire_detail["rounds_data"][0].get("finish_date_time").is_none());
    assert!(wire_detail["fight_statisic"].get("max_defeat_avatar").is_none());
    assert!(wire_detail["fight_statisic"].get("shortest_avatar_list").is_none());
    assert!(wire_single["best"].is_null());

    let rows = validate_snapshot(&wire).unwrap();
    let inserted = import_into_pool(&target, &rows).await.unwrap();
    assert_eq!(inserted.role_combat.inserted, 1);
    assert_eq!(inserted.hard_challenge.inserted, 1);
    let stored_stat: String =
      sqlx::query_scalar("SELECT stat FROM main.RoleCombat WHERE uid=$1 AND id=$2")
        .bind("123456789")
        .bind(1_i64)
        .fetch_one(&target)
        .await
        .unwrap();
    let stored_detail: String =
      sqlx::query_scalar("SELECT detail FROM main.RoleCombat WHERE uid=$1 AND id=$2")
        .bind("123456789")
        .bind(1_i64)
        .fetch_one(&target)
        .await
        .unwrap();
    let stored_single: String =
      sqlx::query_scalar("SELECT single FROM main.HardChallenge WHERE uid=$1 AND id=$2")
        .bind("123456789")
        .bind(1_i64)
        .fetch_one(&target)
        .await
        .unwrap();
    assert!(
      serde_json::from_str::<Value>(&stored_stat).unwrap().get("tarot_finished_cnt").is_none()
    );
    let stored_detail: Value = serde_json::from_str(&stored_detail).unwrap();
    assert!(stored_detail["detail_stat"].get("tarot_finished_cnt").is_none());
    assert!(stored_detail["rounds_data"][0].get("is_tarot").is_none());
    assert!(stored_detail["rounds_data"][0].get("tarot_serial_no").is_none());
    assert!(stored_detail["rounds_data"][0].get("finish_date_time").is_none());
    assert!(stored_detail["fight_statisic"].get("max_defeat_avatar").is_none());
    assert!(stored_detail["fight_statisic"].get("shortest_avatar_list").is_none());
    assert!(serde_json::from_str::<Value>(&stored_single).unwrap()["best"].is_null());

    let again = import_into_pool(&source, &rows).await.unwrap();
    assert_eq!(again.role_combat.identical, 1);
    assert_eq!(again.hard_challenge.identical, 1);
    assert_legacy_retained(&source, &TABLES[2], &combat_row).await;
    assert_legacy_retained(&source, &TABLES[3], &challenge_row).await;
  });
}

/// 不猜测缺失的整个剧诗详情；保留安全的字段级错误而不泄露原内容。
/// @since Beta v0.14.2
#[test]
fn unknown_combat_detail_is_not_fabricated() {
  tauri::async_runtime::block_on(async {
    let source = pool().await;
    let mut row = combat("123456789", 1);
    row["hasDetailData"] = json!(0);
    row["detail"] = json!("null");
    let mut tx = source.begin().await.unwrap();
    let table = &TABLES[2];
    let projection = check_schema(&mut tx, table, SchemaUse::Import).await.unwrap();
    insert_record(&mut tx, table, &projection, row.as_object().unwrap()).await.unwrap();
    tx.commit().await.unwrap();
    let error = export_from_pool(&source).await.unwrap_err();
    assert!(error.starts_with("SYNC_INVALID：RoleCombat.detail "));
    let retained: String =
      sqlx::query_scalar("SELECT detail FROM main.RoleCombat").fetch_one(&source).await.unwrap();
    assert_eq!(retained, "null");
  });
}

/// 导出不泄露储存中的阵容外链，合并不覆盖本机外链，也不误报冲突。
/// @since Beta v0.14.2
#[test]
fn lineup_links_stay_local_and_do_not_cause_conflicts() {
  tauri::async_runtime::block_on(async {
    let db = pool().await;
    let original = combat("123456789", 1);
    let input = snapshot(vec![], vec![], vec![original.clone()], vec![]);
    import_into_pool(&db, &validate_snapshot(&input).unwrap()).await.unwrap();
    let mut detail = parse_nested(&original["detail"]).unwrap();
    detail["lineup_link"] = json!("https://example.invalid/private?token=LOCAL_LINK_SENTINEL");
    let local_detail = detail.to_string();
    sqlx::query("UPDATE main.RoleCombat SET detail = $1 WHERE uid = $2 AND id = $3")
      .bind(&local_detail)
      .bind("123456789")
      .bind(1_i64)
      .execute(&db)
      .await
      .unwrap();
    let exported = export_from_pool(&db).await.unwrap();
    assert_eq!(exported, input);
    assert!(!exported.contains("LOCAL_LINK_SENTINEL"));
    let stats = import_into_pool(&db, &validate_snapshot(&exported).unwrap()).await.unwrap();
    assert_eq!(stats.role_combat.identical, 1);
    assert_eq!(stats.role_combat.conflicts, 0);
    let retained: String =
      sqlx::query_scalar("SELECT detail FROM main.RoleCombat WHERE uid = $1 AND id = $2")
        .bind("123456789")
        .bind(1_i64)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(retained, local_detail);
  });
}

/// 含单引号的正常业务文本经同步和 SQLite 往返后原样保留。
/// @since Beta v0.14.2
#[test]
fn quoted_business_text_round_trips_without_sql_restrictions() {
  tauri::async_runtime::block_on(async {
    for version in [SNAPSHOT_VERSION] {
      let mut spiral = abyss("123456789", 1);
      spiral["maxFloor"] = json!("Floor's 12-3");
      let mut floors = parse_nested(&spiral["floors"]).unwrap();
      floors[0]["levels"][0]["upBattle"]["monsters"][0]["name"] = json!("Enemy's name");
      spiral["floors"] = json!(floors.to_string());
      let mut theatre = combat("123456789", 1);
      let mut detail = parse_nested(&theatre["detail"]).unwrap();
      detail["rounds_data"][0]["avatars"][0]["name"] = json!("Hero's name");
      detail["rounds_data"][0]["buffs"][0]["name"] = json!("Hero's blessing");
      detail["rounds_data"][0]["buffs"][0]["level_effect"][0]["desc"] =
        json!("<color=#3399CC>Hero's power<br />50%</color>");
      theatre["detail"] = json!(detail.to_string());
      let mut wire: Value = serde_json::from_str(&snapshot(
        vec![],
        vec![spiral],
        vec![theatre],
        vec![challenge("123456789", 1, "Stage's name")],
      ))
      .unwrap();
      wire["version"] = json!(version);
      let records = validate_snapshot(&wire.to_string()).unwrap();
      let db = pool().await;
      let first = import_into_pool(&db, &records).await.unwrap();
      assert_eq!(first.spiral_abyss.inserted, 1);
      assert_eq!(first.role_combat.inserted, 1);
      assert_eq!(first.hard_challenge.inserted, 1);
      let exported: Value = serde_json::from_str(&export_from_pool(&db).await.unwrap()).unwrap();
      assert_eq!(exported["tables"], wire["tables"]);
      let second = import_into_pool(&db, &records).await.unwrap();
      assert_eq!(second.spiral_abyss.identical, 1);
      assert_eq!(second.role_combat.identical, 1);
      assert_eq!(second.hard_challenge.identical, 1);
    }
  });
}

/// 保留安全文字、颜色和换行，仍拒绝不支持的 HTML 与阵容外链。
/// @since Beta v0.14.2
#[test]
fn text_and_unused_link_boundaries() {
  assert!(safe_text(&json!(
    "D's & E<color=#3399CCFF>50%<br /><color=#123456>测试</color></color>"
  )));
  for text in [
    "<img src=x onerror=alert(1)>",
    "<color=red>text</color>",
    "<br onload=x>",
    "{LINK#\" onclick=\"x}a{/LINK}",
    "</color>",
  ] {
    assert!(!safe_text(&json!(text)), "dangerous markup accepted");
  }
  assert!(safe_text(&json!("D's")));
  let mut row = combat("123456789", 1);
  let mut detail = parse_nested(&row["detail"]).unwrap();
  detail["lineup_link"] = json!("https://example.com/private?not_a_real_token=sensitive_sentinel");
  row["detail"] = json!(detail.to_string());
  assert_eq!(
    validate_snapshot(&snapshot(vec![], vec![], vec![row], vec![])).unwrap_err(),
    UNSUPPORTED_LINEUP
  );
}
