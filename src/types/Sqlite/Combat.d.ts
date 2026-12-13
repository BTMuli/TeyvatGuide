/**
 * 幻想真境剧诗类型定义文件
 * @since Beta v0.14.2
 */

declare namespace TGApp.Sqlite.Combat {
  /**
   * 本机剧诗概况；历史记录可能没有月谕、幻剧之花和助演统计。
   * @since Beta v0.14.2
   */
  type Stat = Omit<
    TGApp.Game.Combat.Stat,
    "tarot_finished_cnt" | "coin_num" | "avatar_bonus_num" | "rent_cnt"
  > & {
    tarot_finished_cnt?: number;
    coin_num?: number;
    avatar_bonus_num?: number;
    rent_cnt?: number;
  };

  /**
   * 本机剧诗角色摘要；历史图标可缺，统计值保留数字或字符串原样。
   * @since Beta v0.14.2
   */
  type FightAvatar = Omit<TGApp.Game.Combat.AvatarMini, "avatar_icon" | "value"> & {
    avatar_icon?: string;
    value: string | number;
  };

  /**
   * 本机剧诗助益；历史记录的效果列表可能缺失或显式为空。
   * @since Beta v0.14.2
   */
  type Buff = Omit<TGApp.Game.Combat.Buff, "level_effect"> & {
    level_effect?: Array<
      TGApp.Game.Combat.BuffEffect & {
        links?: Record<string, { id: number; name: string; desc: string }>;
      }
    > | null;
  };

  /**
   * 本机剧诗卡片；历史记录可能缺少描述和强化标记。
   * @since Beta v0.14.2
   */
  type Card = {
    icon: string;
    name: string;
    id: number;
    desc?: string;
    is_enhanced?: boolean;
  };

  /**
   * 本机剧诗轮次助益；普通卡片沿用上游必填描述，助益保留存储层扩展字段。
   * @since Beta v0.14.2
   */
  type RoundBuff = Buff | Exclude<TGApp.Game.Combat.RoundBuff, TGApp.Game.Combat.Buff>;

  /**
   * 本机剧诗单幕；历史记录可能缺少完成日期和月谕字段。
   * @since Beta v0.14.2
   */
  type Round = {
    avatars: Array<TGApp.Game.Combat.Avatar>;
    choice_cards: Array<Card>;
    buffs: Array<RoundBuff>;
    is_get_medal: boolean;
    round_id: number;
    finish_time: string;
    finish_date_time?: TGApp.Game.Base.DateTime | null;
    enemies: Array<TGApp.Game.Combat.Enemy>;
    splendour_buff?: {
      summary: TGApp.Game.Combat.SplendourBuffSummary;
      buffs: Array<Buff>;
    } | null;
    is_tarot?: boolean;
    tarot_serial_no?: number;
  };

  /**
   * 本机剧诗详情；旧战斗摘要可缺失，也可显式为空。
   * @since Beta v0.14.2
   */
  type Detail = {
    rounds_data: Array<Round>;
    detail_stat?: Stat | null;
    lineup_link?: string | null;
    backup_avatars: Array<TGApp.Game.Combat.Avatar>;
    fight_statisic: {
      total_use_time: number;
      is_show_battle_stats: boolean;
      max_defeat_avatar?: FightAvatar | null;
      max_damage_avatar?: FightAvatar | null;
      max_take_damage_avatar?: FightAvatar | null;
      total_coin_consumed?: FightAvatar | null;
      shortest_avatar_list?: Array<FightAvatar> | null;
    };
  };

  /**
   * 数据库-幻想真境剧诗表
   * @since Beta v0.14.2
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
     * @remarks 序列化，反序列化后是 {@link Stat} 类型
     */
    stat: string;
    /**
     * 详情
     * @remarks 序列化，反序列化后是 {@link Detail} 类型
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
    stat: Stat;
    /** 详情 */
    detail: Detail;
    /** 更新时间 */
    updated: string;
  };
}
