/**
 * 国服官服兑换支持的游戏配置
 * @since Beta v0.14.2
 * @remarks 覆盖当前米游社已上线分区，排除大别野与未上线游戏。
 */

const configs: Array<TGApp.Game.Redeem.Config> = [
  {
    gid: 1,
    biz: "bh3_cn",
    name: "崩坏3",
    host: "api-takumi.mihoyo.com",
  },
  {
    gid: 2,
    biz: "hk4e_cn",
    name: "原神",
    host: "hk4e-api.mihoyo.com",
  },
  {
    gid: 3,
    biz: "bh2_cn",
    name: "崩坏学园2",
    host: "api-takumi.mihoyo.com",
  },
  {
    gid: 4,
    biz: "nxx_cn",
    name: "未定事件簿",
    host: "api-takumi.mihoyo.com",
  },
  {
    gid: 6,
    biz: "hkrpg_cn",
    name: "崩坏：星穹铁道",
    host: "public-operation-hkrpg.mihoyo.com",
  },
  {
    gid: 8,
    biz: "nap_cn",
    name: "绝区零",
    host: "public-operation-nap.mihoyo.com",
  },
  {
    gid: 10,
    biz: "hyg_cn",
    name: "星布谷地",
    host: "hyg-sdk-s.mihoyo.com",
  },
];

/**
 * 按社区分区获取兑换配置
 * @since Beta v0.13.0
 * @param gid - 分区 ID
 * @returns 支持的游戏配置
 */
export function getRedeemConfig(gid: number): TGApp.Game.Redeem.Config | undefined {
  return configs.find((config) => config.gid === gid);
}

/**
 * 按游戏标识获取兑换配置
 * @since Beta v0.13.0
 * @param biz - 游戏标识
 * @returns 支持的游戏配置
 */
export function getRedeemConfigByBiz(biz: string): TGApp.Game.Redeem.Config | undefined {
  return configs.find((config) => config.biz === biz);
}

/**
 * 根据 isOfficial 判断角色是否为支持兑换的国服官服角色
 * @since Beta v0.14.2
 * @param role - 绑定游戏角色
 * @returns 是否可兑换
 * @remarks isOfficial 是绑定接口 is_official 入库后的 0/1 标记，不按 region 推断。
 */
export function isRedeemRoleSupported(role: TGApp.Sqlite.Account.Game): boolean {
  return role.isOfficial === 1 && getRedeemConfigByBiz(role.gameBiz) !== undefined;
}
