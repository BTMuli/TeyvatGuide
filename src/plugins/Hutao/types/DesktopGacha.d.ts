/**
 * 胡桃通行证桌面授权祈愿接口类型。
 * @since Beta v0.14.2
 */

declare namespace TGApp.Plugins.Hutao.DesktopGacha {
  /**
   * 云端祈愿备份入口。
   * @since Beta v0.14.2
   */
  type EntryItem = {
    /** 游戏 UID */
    Uid: string;
    /** 云端记录数量 */
    ItemCount: number;
    /** 是否被共享统计排除 */
    Excluded: boolean;
  };

  /**
   * 云端祈愿备份入口响应。
   * @since Beta v0.14.2
   */
  type EntryRes = Array<EntryItem>;

  /**
   * 分页读取云端祈愿记录的响应。
   * @since Beta v0.14.2
   */
  type RecordsRes = {
    /** 当前页记录，按 ID 降序排列 */
    Items: Array<GachaLog>;
    /** 下一页游标，没有下一页时为空 */
    NextBeforeId: string | null;
  };

  /**
   * 云端祈愿记录。
   * @since Beta v0.14.2
   */
  type GachaLog = {
    /** 卡池类型 */
    GachaType: number;
    /** UIGF 卡池类型 */
    QueryType: number;
    /** 物品 ID */
    ItemId: number;
    /** ISO 8601 时间 */
    Time: string;
    /** 十进制记录 ID。必须按字符串处理以避免精度丢失 */
    Id: string;
  };

  /**
   * 上传祈愿记录的请求体。
   * @since Beta v0.14.2
   */
  type UploadData = {
    /** 游戏 UID */
    Uid: string;
    /** 待上传记录，单次最多 5,000 条 */
    Items: Array<GachaLog>;
  };

  /**
   * 上传祈愿记录的响应。
   * @since Beta v0.14.2
   */
  type UploadRes = {
    /** 本次新保存的记录数 */
    saveCount: number;
  };
}
