/**
 * 幻想真境剧诗类型定义文件
 * @since Beta v0.14.2
 */

declare namespace TGApp.Sqlite.Combat {
  /**
   * 幻想真境剧诗的持久化概况
   * @since Beta v0.14.2
   * @remarks
   * 以当前游戏数据为基线，但保留历史 SQLite/Hutao 记录缺失月谕完成数的形状。
   * 当前 API 的完整形状仍由 {@link TGApp.Game.Combat.Stat} 约束。
   */
  type StoredStat = Omit<TGApp.Game.Combat.Stat, "tarot_finished_cnt"> &
    Partial<Pick<TGApp.Game.Combat.Stat, "tarot_finished_cnt">>;

  /**
   * 幻想真境剧诗的持久化回合
   * @since Beta v0.14.2
   * @remarks
   * 历史记录可能缺失完成日期、月谕标记或月谕序号；不为这些字段补造默认值。
   * 当前 API 的完整形状仍由 {@link TGApp.Game.Combat.RoundData} 约束。
   */
  type StoredRound = Omit<
    TGApp.Game.Combat.RoundData,
    "finish_date_time" | "is_tarot" | "tarot_serial_no"
  > &
    Partial<Pick<TGApp.Game.Combat.RoundData, "finish_date_time" | "is_tarot" | "tarot_serial_no">>;

  /**
   * 幻想真境剧诗的持久化战斗统计
   * @since Beta v0.14.2
   * @remarks
   * 历史记录可省略战斗摘要或以 `null` 保存摘要，最短队伍还可为 `null` 或空数组。
   * 当前 API 的完整形状仍由 {@link TGApp.Game.Combat.FightStatisic} 约束。
   */
  type StoredFight = Omit<
    TGApp.Game.Combat.FightStatisic,
    | "max_defeat_avatar"
    | "max_damage_avatar"
    | "max_take_damage_avatar"
    | "total_coin_consumed"
    | "shortest_avatar_list"
  > &
    Partial<
      Pick<
        TGApp.Game.Combat.FightStatisic,
        "max_defeat_avatar" | "max_damage_avatar" | "max_take_damage_avatar" | "total_coin_consumed"
      >
    > & {
      /** 最快完成演出队伍；历史记录可缺失、为 `null` 或为空数组。 */
      shortest_avatar_list?: Array<TGApp.Game.Combat.AvatarMini> | null;
    };

  /**
   * 幻想真境剧诗的持久化详情
   * @since Beta v0.14.2
   * @remarks 使用存储层的概况、回合和战斗统计，保留历史缺失字段。
   */
  type StoredDetail = Omit<
    TGApp.Game.Combat.Detail,
    "rounds_data" | "detail_stat" | "fight_statisic"
  > & {
    /** 轮次数据 */
    rounds_data: Array<StoredRound>;
    /** 详细状态 */
    detail_stat: StoredStat;
    /** 战斗数据 */
    fight_statisic: StoredFight;
  };

  /**
   * 数据库-幻想真境剧诗表
   * @since Beta v0.6.3
   * @remarks RoleCombat 表
   */
  type TableRaw = {
    /** 用户 UID */
    uid: string;
    /** 剧诗 ID */
    id: number;
    /** 开始时间 */
    startTime: string;
    /** 结束时间 */
    endTime: string;
    /** 是否有数据 */
    hasData: 0 | 1;
    /** 是否有详细数据 */
    hasDetailData: 0 | 1;
    /**
     * 概况
     * @remarks 序列化，反序列化后是 {@link TGApp.Sqlite.Combat.StoredStat} 类型
     */
    stat: string;
    /**
     * 详情
     * @remarks 序列化，反序列化后是 {@link TGApp.Sqlite.Combat.StoredDetail} 类型
     */
    detail: string;
    /** 更新时间 */
    updated: string;
  };

  /**
   * 幻想真境剧诗数据
   * @since Beta v0.14.2
   * @remarks 解析自 {@link TableRaw} 数据
   */
  type TableTrans = {
    /** 用户 UID */
    uid: string;
    /** 剧诗 ID */
    id: number;
    /** 开始时间 */
    startTime: string;
    /** 结束时间 */
    endTime: string;
    /** 是否有数据 */
    hasData: boolean;
    /** 是否有详细数据 */
    hasDetailData: boolean;
    /** 概况 */
    stat: StoredStat;
    /** 详情 */
    detail: StoredDetail;
    /** 更新时间 */
    updated: string;
  };
}
