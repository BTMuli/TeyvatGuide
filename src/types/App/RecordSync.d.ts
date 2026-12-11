/**
 * 跨设备记录同步的快照概要。
 * @since Beta v0.14.2
 */
declare namespace TGApp.App.RecordSync {
  /**
   * 已校验快照中各类记录的数量。
   * @since Beta v0.14.2
   */
  type SnapshotCounts = {
    gachaRecords: number;
    spiralAbyss: number;
    roleCombat: number;
    hardChallenge: number;
  };

  /**
   * 只读历史快照概要；时间取自服务器文件修改时间，失败项不返回推测数据。
   * @since Beta v0.14.2
   */
  type SnapshotSummary = {
    snapshotId: string;
    modifiedAt: string | null;
    byteLength: number | null;
    counts: SnapshotCounts | null;
    error: string | null;
  };

  /**
   * 已脱敏、可在同步结果页展示的单条冲突记录。
   * @since Beta v0.14.2
   */
  type ConflictDisplayRecord = {
    key: string;
    title: string;
    identityLabel: string;
    identity: string;
    uid: string;
    time: string;
    changes: Array<{
      field: string;
      values?: {
        local: string;
        snapshot: string;
      };
    }>;
  };
}
