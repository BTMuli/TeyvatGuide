/**
 * 跨设备记录同步的快照概要。
 * @since Beta v0.14.2
 */
declare namespace TGApp.App.RecordSync {
  /** WebDAV 手动同步的操作方向。 @since Beta v0.14.2 */
  type SyncOperation = "publish" | "pull";

  /** WebDAV 同步向导的步骤编号。 @since Beta v0.14.2 */
  type SyncStep = 1 | 2 | 3;

  /** WebDAV 同步向导当前进行中的操作。 @since Beta v0.14.2 */
  type SyncBusyOperation =
    | SyncOperation
    | "save"
    | "forget"
    | "check"
    | "adopt"
    | "test"
    | "continue"
    | "browse"
    | "scan"
    | "summaries";

  /** 子目录的原始 URL 路径段，只在展示名称时解码。 @since Beta v0.14.2 */
  type SyncDirectoryListing = { directories: Array<string> };

  /** 发布条件。兼容模式只允许追加，不接受调用方指定的快照 ID。 @since Beta v0.14.2 */
  type PublishExpectation =
    | { kind: "empty" }
    | { kind: "append" }
    | { kind: "resume"; snapshotId: string; sha256: string; hasManifest: boolean }
    | { kind: "existing"; snapshotId: string; sha256: string };

  /** WebDAV 目录扫描的可用操作与已验证的当前快照。 @since Beta v0.14.2 */
  type SyncDirectoryScan = {
    kind: "empty" | "retry" | "ready" | "history" | "foreign" | "invalid" | "unverified";
    snapshotId: string | null;
    /** 仅在当前快照内容校验通过后提供，上传受限时仍可用于比对。 */
    snapshotSha256: string | null;
    /** 独立历史清单是否与当前快照一致。 */
    historyVerified: boolean;
    historyIds: Array<string>;
    historyListed: boolean;
    publishExpectation: PublishExpectation | null;
    canPull: boolean;
    message: string;
  };

  /** WebDAV 地址与目录合成后的目标。 @since Beta v0.14.2 */
  type ComposedEndpoint = {
    address: string;
    protocol: "http:" | "https:";
    encodedDirectory: string;
  };

  /** WebDAV 地址与账号。 @since Beta v0.14.2 */
  type SyncEndpoint = { address: string; username: string };

  /** WebDAV 地址、账号和协议。 @since Beta v0.14.2 */
  type SyncSettings = SyncEndpoint & { protocol: "http:" | "https:" };

  /** 传递给同步命令的连接信息。 @since Beta v0.14.2 */
  type SyncConnection = SyncEndpoint & {
    password: string | null;
    useProxy: boolean;
    unsafeHttp: boolean;
    compatibilityMode: boolean;
    credentialSession?: string;
  };

  /** 同步命令参数，其他字段由原调用方保持各命令的类型。 @since Beta v0.14.2 */
  type SyncConnectionArgs = { connection: SyncConnection } & Record<string, unknown>;

  /** 发布记录后的快照确认结果。 @since Beta v0.14.2 */
  type PublishOutcome = {
    snapshotId: string;
    sha256: string;
    unchanged?: true;
    historicalVerified: true;
    currentConfirmed: boolean;
    currentIssue: "conflict" | "auth" | "unknown" | null;
    historyOnly?: true;
  };

  /** 只包含系统凭据状态和凭据绑定信息，不包含密码。 @since Beta v0.14.2 */
  type SyncCredentialStatus = {
    available: boolean;
    maxPasswordBytes: number;
    hasSaved: boolean;
    saved: SyncEndpoint | null;
  };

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
   * 只读历史快照概要；时间取自独立清单，只有按需校验快照后才返回记录数量。
   * @since Beta v0.14.2
   */
  type SnapshotSummary = {
    snapshotId: string;
    modifiedAt: string | null;
    byteLength: number | null;
    counts: SnapshotCounts | null;
    error: string | null;
  };

  /** 当前目录中已成功读取的历史快照概要，按快照 ID 缓存。 @since Beta v0.14.2 */
  type SnapshotSummaryCache = Partial<Record<string, SnapshotSummary>>;

  /** 可采用快照的高难记录类型。 @since Beta v0.14.2 */
  type ConflictChallengeTable = "SpiralAbyss" | "RoleCombat" | "HardChallenge";

  /** 冲突记录的用户选择。 @since Beta v0.14.2 */
  type ConflictDecision = "keepLocal" | "adoptSnapshot";

  /** 冲突记录展示所用的表标识。 @since Beta v0.14.2 */
  type ConflictDisplayTable = ConflictChallengeTable | "GachaRecords";

  /** 冲突明细中的字段标识。 @since Beta v0.14.2 */
  type ConflictField =
    | "id"
    | "uid"
    | "gachaType"
    | "uigfType"
    | "time"
    | "itemId"
    | "name"
    | "type"
    | "rank"
    | "count"
    | "startTime"
    | "endTime"
    | "totalBattleTimes"
    | "totalWinTimes"
    | "maxFloor"
    | "totalStar"
    | "isUnlock"
    | "revealRank"
    | "defeatRank"
    | "damageRank"
    | "takeDamageRank"
    | "normalSkillRank"
    | "energySkillRank"
    | "floors"
    | "skippedFloor"
    | "hasData"
    | "hasDetailData"
    | "stat"
    | "detail"
    | "single"
    | "mp"
    | "blings";

  /** 冲突字段可携带的原始值。 @since Beta v0.14.2 */
  type ConflictValue = string | number | boolean | null;

  /** 冲突记录的快照身份与本机/快照差异；不含原始详情。 @since Beta v0.14.2 */
  type ConflictDetail = {
    table: ConflictDisplayTable;
    uid: string;
    id: string;
    time: string;
    endTime: string | null;
    recordBaseline: string | null;
    changes: Array<{
      field: ConflictField;
      values?: { local: ConflictValue; snapshot: ConflictValue };
    }>;
  };

  /** 实际导入、采用与保留的记录数。 @since Beta v0.14.2 */
  type ImportCount = {
    inserted: number;
    identical: number;
    conflicts: number;
    adopted: number;
  };

  /** 各类型全部本机冲突的基线摘要；采用时只发送所选类型。 @since Beta v0.14.2 */
  type ConflictBaselines = Partial<Record<ConflictChallengeTable, string>>;

  /** 绑定本机行基线的逐条决定，不回传记录内容。 @since Beta v0.14.2 */
  type ConflictRecordRequest = {
    table: ConflictChallengeTable;
    uid: string;
    id: string;
    recordBaseline: string;
    decision: ConflictDecision;
  };

  /** 按全部冲突计数的可选采用项，不依赖有界明细。 @since Beta v0.14.2 */
  type AdoptionOption = {
    table: ConflictChallengeTable;
    conflicts: number;
    baseline: string;
  };

  /** 拉取结果、固定快照来源和完整冲突基线；明细仅用于有界展示。 @since Beta v0.14.2 */
  type ImportStats = {
    gachaRecords: ImportCount;
    spiralAbyss: ImportCount;
    roleCombat: ImportCount;
    hardChallenge: ImportCount;
    conflictDetails: Array<ConflictDetail>;
    omittedConflicts: number;
    conflictBaselines: ConflictBaselines;
    source: { snapshotId: string; sha256: string };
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
    table: ConflictDisplayTable;
    adoptable: boolean;
    changes: Array<{
      field: string;
      values?: {
        local: string;
        snapshot: string;
      };
    }>;
  };

  /** 冲突处理左侧按类型分组的摘要。 @since Beta v0.14.2 */
  type ConflictDisplayGroup = {
    table: ConflictDisplayTable;
    title: string;
    total: number;
    adoptable: boolean;
  };

  /** 冲突页面当前的批量默认决定与逐条例外。 @since Beta v0.14.2 */
  type ConflictDraft = {
    adoptedTypes: Array<ConflictChallengeTable>;
    decisions: Record<string, ConflictDecision>;
  };

  /** 冲突页面可作用的范围。 @since Beta v0.14.2 */
  type ConflictTarget =
    | { scope: "all" }
    | { scope: "group"; table: ConflictDisplayTable }
    | { scope: "record"; key: string };

  /** 冲突范围当前的有效状态与可用操作。 @since Beta v0.14.2 */
  type ConflictScopeState = {
    total: number;
    decision: ConflictDecision | null;
    canAdopt: boolean;
    canKeep: boolean;
  };

  /** 冲突统计、选择草稿与同步请求之间的完整纯函数投影。 @since Beta v0.14.2 */
  type ConflictSelection = {
    records: Array<ConflictDisplayRecord>;
    groups: Array<ConflictDisplayGroup>;
    rows: Array<ImportCount & { label: string }>;
    adoptionOptions: Array<AdoptionOption>;
    selectedOptions: Array<AdoptionOption>;
    selectedRecords: Array<ConflictRecordRequest>;
    selectedCount: number;
    retainedCount: number;
    baselines: ConflictBaselines;
    scopeDescription: string;
  };
}
