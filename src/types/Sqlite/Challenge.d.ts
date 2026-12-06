/**
 * 幽境危战类型定义文件
 * @since Beta v0.14.2
 */

declare namespace TGApp.Sqlite.Challenge {
  /**
   * 幽境危战表原始数据
   * @since Beta v0.14.2
   * @remarks
   * HardChallenge 表的原始行，`startTime`/`endTime` 保留数据库中的原字符串或 `null`。
   * 页面解析与同步校验沿用各自的现有规则，类型本身不保证日期格式或起止组合有效。
   */
  type TableRaw = {
    /** 用户UID */
    uid: string | null;
    /** 数据 ID */
    id: number | null;
    /**
     * 期次开始时间；新 API 写入为 UTC ISO 字符串 `yyyy-MM-ddTHH:mm:ss.SSSZ`。
     * 旧 API 写入器保存无时区的 `yyyy-MM-dd HH:mm:ss`，现有页面按读取设备的本机时间解释。
     * 原始行可为 `null`；不猜测或改写旧值的来源时区。
     */
    startTime: string | null;
    /**
     * 期次结束时间；新 API 写入为 UTC ISO 字符串 `yyyy-MM-ddTHH:mm:ss.SSSZ`。
     * 旧 API 写入器保存无时区的 `yyyy-MM-dd HH:mm:ss`，现有页面按读取设备的本机时间解释。
     * 原始行可为 `null`；不猜测或改写旧值的来源时区。
     */
    endTime: string | null;
    /** 挑战名称 */
    name: string | null;
    /**
     * 单人挑战数据
     * @remarks 序列化，反序列化后是 {@link TGApp.Game.Challenge.Challenge} 类型
     */
    single?: string | null;
    /**
     * 联机挑战数据
     * @remarks 序列化，反序列化后是 {@link TGApp.Game.Challenge.Challenge} 类型
     */
    mp?: string | null;
    /**
     * 赋光数据
     * @remarks 序列化，反序列化后是 {@link TGApp.Game.Challenge.ChallengeBlings} 类型
     */
    blings?: string | null;
    /** 更新时间 */
    updated: string | null;
  };

  /**
   * 幽境危战解析数据
   * @since Beta v0.14.2
   * @remarks
   * 从 {@link TableRaw} 解析而来的数据，`startTime`/`endTime` 原样传递。
   * 保留 `string` 以承载新旧数据，不表示日期格式或起止组合已经通过校验。
   */
  type TableTrans = {
    /** 用户UID */
    uid: string;
    /** 数据 ID */
    id: number;
    /** 期次开始时间；可为新 API 写入的 UTC ISO 字符串或旧本机时间字符串 */
    startTime: string;
    /** 期次结束时间；可为新 API 写入的 UTC ISO 字符串或旧本机时间字符串 */
    endTime: string;
    /** 挑战名称 */
    name: string;
    /** 单人挑战数据 */
    single: TGApp.Game.Challenge.Challenge;
    /** 联机挑战数据 */
    mp: TGApp.Game.Challenge.Challenge;
    /** 赋光数据 */
    blings: TGApp.Game.Challenge.ChallengeBlings;
    /** 更新时间 */
    updated: string;
  };
}
