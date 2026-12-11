/**
 * WebDAV 冲突记录的类型配置、展示映射与选择模型。
 * @since Beta v0.14.2
 */

/**
 * 同步记录表的运行时配置。
 * @since Beta v0.14.2
 */
type RecordSyncTableConfig = {
  table: TGApp.App.RecordSync.ConflictDisplayTable;
  statKey: keyof TGApp.App.RecordSync.SnapshotCounts;
  title: string;
  detailTitle?: string;
  adoptable: boolean;
};

/** 按同步结果页顺序排列的记录表配置。 @since Beta v0.14.2 */
export const RecordSyncTables: Array<RecordSyncTableConfig> = [
  {
    table: "GachaRecords",
    statKey: "gachaRecords",
    title: "祈愿",
    detailTitle: "祈愿记录",
    adoptable: false,
  },
  { table: "SpiralAbyss", statKey: "spiralAbyss", title: "深境螺旋", adoptable: true },
  { table: "RoleCombat", statKey: "roleCombat", title: "幻想真境剧诗", adoptable: true },
  { table: "HardChallenge", statKey: "hardChallenge", title: "幽境危战", adoptable: true },
];

const ConflictFieldLabel: Record<TGApp.App.RecordSync.ConflictField, string> = {
  id: "期次",
  uid: "游戏 UID",
  gachaType: "祈愿卡池",
  uigfType: "归并卡池",
  time: "祈愿时间",
  itemId: "物品 ID",
  name: "期次名称",
  type: "物品类型",
  rank: "稀有度",
  count: "数量",
  startTime: "开始时间",
  endTime: "结束时间",
  totalBattleTimes: "总战斗次数",
  totalWinTimes: "总胜利次数",
  maxFloor: "最深抵达",
  totalStar: "总星数",
  isUnlock: "是否解锁",
  revealRank: "出战次数排行",
  defeatRank: "最多击败排行",
  damageRank: "最强一击排行",
  takeDamageRank: "最多承伤排行",
  normalSkillRank: "元素战技排行",
  energySkillRank: "元素爆发排行",
  floors: "楼层详情",
  skippedFloor: "跳过楼层",
  hasData: "有战绩",
  hasDetailData: "有战绩详情",
  stat: "战绩概况",
  detail: "战斗详情",
  single: "单人战绩",
  mp: "联机战绩",
  blings: "赋光角色",
};

/**
 * 获取冲突表的完整标题。
 * @since Beta v0.14.2
 * @param table - 冲突表标识
 * @returns 冲突表标题
 */
export function getConflictTableLabel(table: TGApp.App.RecordSync.ConflictDisplayTable): string {
  const config = RecordSyncTables.find((item) => item.table === table);
  return config?.detailTitle ?? config?.title ?? table;
}

/**
 * 获取冲突字段的展示标题。
 * @since Beta v0.14.2
 * @param table - 冲突表标识
 * @param field - 冲突字段标识
 * @returns 冲突字段标题
 */
function getConflictFieldLabel(
  table: TGApp.App.RecordSync.ConflictDisplayTable,
  field: TGApp.App.RecordSync.ConflictField,
): string {
  if (table === "GachaRecords") {
    if (field === "id") return "祈愿 ID";
    if (field === "name") return "祈愿名称";
  }
  return ConflictFieldLabel[field];
}

/**
 * 获取单条记录对应的默认决定。
 * @since Beta v0.14.2
 * @param table - 冲突表标识
 * @param draft - 当前选择草稿
 * @returns 记录默认决定
 */
function getDefaultDecision(
  table: TGApp.App.RecordSync.ConflictDisplayTable,
  draft: TGApp.App.RecordSync.ConflictDraft,
): TGApp.App.RecordSync.ConflictDecision {
  return table !== "GachaRecords" && draft.adoptedTypes.includes(table)
    ? "adoptSnapshot"
    : "keepLocal";
}

/**
 * 获取记录的有效决定；不可逐条采用的记录仍继承所在组默认决定。
 * @since Beta v0.14.2
 * @param record - 冲突展示记录
 * @param draft - 当前选择草稿
 * @returns 记录有效决定
 */
export function getConflictDecision(
  record: TGApp.App.RecordSync.ConflictDisplayRecord,
  draft: TGApp.App.RecordSync.ConflictDraft,
): TGApp.App.RecordSync.ConflictDecision {
  const defaultDecision = getDefaultDecision(record.table, draft);
  if (record.table === "GachaRecords" || !record.adoptable) return defaultDecision;
  return draft.decisions[record.key] ?? defaultDecision;
}

/**
 * 获取某类冲突的批量基线。
 * @since Beta v0.14.2
 * @param stats - 拉取统计
 * @param table - 冲突表标识
 * @returns 批量基线，不支持批量采用时返回 undefined
 */
function getBatchBaseline(
  stats: TGApp.App.RecordSync.ImportStats,
  table: TGApp.App.RecordSync.ConflictDisplayTable,
): string | undefined {
  if (table === "GachaRecords") return undefined;
  return stats.conflictBaselines[table];
}

/**
 * 生成原始冲突明细的稳定键。
 * @since Beta v0.14.2
 * @param detail - 原始冲突明细
 * @returns 冲突明细键
 */
function getConflictKey(detail: TGApp.App.RecordSync.ConflictDetail): string {
  return `${detail.table}:${detail.uid}:${detail.id}`;
}

/**
 * 格式化冲突明细中的值。
 * @since Beta v0.14.2
 * @param field - 字段标识
 * @param value - 原始值
 * @param formatUid - UID 展示格式化函数
 * @returns 字段展示文本
 */
function formatConflictValue(
  field: TGApp.App.RecordSync.ConflictField,
  value: TGApp.App.RecordSync.ConflictValue,
  formatUid: (value: string | number) => string,
): string {
  if (value === null) return "无值";
  if (value === "") return "空文本";
  if (typeof value === "boolean") return value ? "是" : "否";
  return field === "uid" ? formatUid(value) : String(value);
}

/**
 * 将原始冲突明细转换为可展示记录。
 * @since Beta v0.14.2
 * @param detail - 原始冲突明细
 * @param formatUid - UID 展示格式化函数
 * @returns 可展示的冲突记录
 */
function toDisplayRecord(
  detail: TGApp.App.RecordSync.ConflictDetail,
  formatUid: (value: string | number) => string,
): TGApp.App.RecordSync.ConflictDisplayRecord {
  return {
    key: getConflictKey(detail),
    title: getConflictTableLabel(detail.table),
    identityLabel: getConflictFieldLabel(detail.table, "id"),
    identity: detail.id,
    uid: formatUid(detail.uid),
    time: detail.endTime === null ? detail.time : `${detail.time} 至 ${detail.endTime}`,
    table: detail.table,
    adoptable: detail.table !== "GachaRecords" && detail.recordBaseline !== null,
    changes: detail.changes.map((change) => ({
      field: getConflictFieldLabel(detail.table, change.field),
      values:
        change.values === undefined
          ? undefined
          : {
              local: formatConflictValue(change.field, change.values.local, formatUid),
              snapshot: formatConflictValue(change.field, change.values.snapshot, formatUid),
            },
    })),
  };
}

/**
 * 获取指定冲突组中已展示记录的有效决定。
 * @since Beta v0.14.2
 * @param records - 已展示冲突记录
 * @param group - 冲突组
 * @param draft - 当前选择草稿
 * @returns 组的统一决定，混合时返回 null
 */
function getGroupDecision(
  records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>,
  group: TGApp.App.RecordSync.ConflictDisplayGroup,
  draft: TGApp.App.RecordSync.ConflictDraft,
): TGApp.App.RecordSync.ConflictDecision | null {
  const groupRecords = records.filter((record) => record.table === group.table);
  let decision: TGApp.App.RecordSync.ConflictDecision | null = null;
  for (const record of groupRecords) {
    const recordDecision = getConflictDecision(record, draft);
    if (decision === null) decision = recordDecision;
    else if (recordDecision !== decision) return null;
  }
  const hidden = Math.max(0, group.total - groupRecords.length);
  if (hidden > 0) {
    const defaultDecision = getDefaultDecision(group.table, draft);
    if (decision === null) decision = defaultDecision;
    else if (decision !== defaultDecision) return null;
  }
  return decision;
}

/**
 * 计算冲突范围的有效决定和可用操作。
 * @since Beta v0.14.2
 * @param records - 已展示冲突记录
 * @param groups - 冲突组摘要
 * @param draft - 当前选择草稿
 * @param target - 目标范围
 * @returns 目标范围状态
 */
export function getConflictScopeState(
  records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>,
  groups: Array<TGApp.App.RecordSync.ConflictDisplayGroup>,
  draft: TGApp.App.RecordSync.ConflictDraft,
  target: TGApp.App.RecordSync.ConflictTarget,
): TGApp.App.RecordSync.ConflictScopeState {
  if (target.scope === "record") {
    const record = records.find((item) => item.key === target.key);
    if (record === undefined) {
      return { total: 0, decision: null, canAdopt: false, canKeep: false };
    }
    const canModify = record.table !== "GachaRecords" && record.adoptable;
    return {
      total: 1,
      decision: getConflictDecision(record, draft),
      canAdopt: canModify,
      canKeep: canModify,
    };
  }

  if (target.scope === "group") {
    const group = groups.find((item) => item.table === target.table);
    if (group === undefined || group.total <= 0) {
      return { total: 0, decision: null, canAdopt: false, canKeep: false };
    }
    return {
      total: group.total,
      decision: getGroupDecision(records, group, draft),
      canAdopt: group.table !== "GachaRecords" && group.adoptable,
      canKeep: true,
    };
  }

  let total = 0;
  let canAdopt = false;
  let decision: TGApp.App.RecordSync.ConflictDecision | null = null;
  let mixed = false;
  for (const group of groups) {
    if (group.total <= 0) continue;
    total += group.total;
    if (group.table !== "GachaRecords" && group.adoptable) canAdopt = true;
    const groupDecision = getGroupDecision(records, group, draft);
    if (groupDecision === null) {
      mixed = true;
      continue;
    }
    if (decision === null) decision = groupDecision;
    else if (decision !== groupDecision) mixed = true;
  }
  return {
    total,
    decision: total === 0 || mixed ? null : decision,
    canAdopt: total > 0 && canAdopt,
    canKeep: total > 0,
  };
}

/**
 * 应用单条、分组或全局冲突决定，返回新的选择草稿。
 * @since Beta v0.14.2
 * @param records - 已展示冲突记录
 * @param groups - 冲突组摘要
 * @param draft - 当前选择草稿
 * @param target - 目标范围
 * @param decision - 要应用的决定
 * @returns 更新后的选择草稿；目标或操作无效时返回原草稿
 */
export function applyConflictDecision(
  records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>,
  groups: Array<TGApp.App.RecordSync.ConflictDisplayGroup>,
  draft: TGApp.App.RecordSync.ConflictDraft,
  target: TGApp.App.RecordSync.ConflictTarget,
  decision: TGApp.App.RecordSync.ConflictDecision,
): TGApp.App.RecordSync.ConflictDraft {
  const state = getConflictScopeState(records, groups, draft, target);
  if (state.total === 0) return draft;
  if (decision === "adoptSnapshot" && !state.canAdopt) return draft;
  if (decision === "keepLocal" && !state.canKeep) return draft;

  if (target.scope === "all") {
    if (decision === "keepLocal") return { adoptedTypes: [], decisions: {} };
    const adoptedTypes: Array<TGApp.App.RecordSync.ConflictChallengeTable> = [];
    for (const group of groups) {
      if (
        group.total > 0 &&
        group.table !== "GachaRecords" &&
        group.adoptable &&
        !adoptedTypes.includes(group.table)
      ) {
        adoptedTypes.push(group.table);
      }
    }
    return { adoptedTypes, decisions: {} };
  }

  if (target.scope === "group") {
    const nextAdoptedTypes = draft.adoptedTypes.filter((table) => table !== target.table);
    if (decision === "adoptSnapshot" && target.table !== "GachaRecords") {
      nextAdoptedTypes.push(target.table);
    }
    const nextDecisions = { ...draft.decisions };
    for (const record of records) {
      if (record.table === target.table) delete nextDecisions[record.key];
    }
    return { adoptedTypes: nextAdoptedTypes, decisions: nextDecisions };
  }

  const record = records.find((item) => item.key === target.key);
  if (record === undefined) return draft;
  const nextDecisions = { ...draft.decisions };
  if (decision === getDefaultDecision(record.table, draft)) delete nextDecisions[record.key];
  else nextDecisions[record.key] = decision;
  return { adoptedTypes: [...draft.adoptedTypes], decisions: nextDecisions };
}

/**
 * 将拉取统计和选择草稿投影为同步结果页与采用请求所需的数据。
 * @since Beta v0.14.2
 * @param stats - 拉取统计，尚未拉取时为 null
 * @param draft - 当前选择草稿
 * @param formatUid - UID 展示格式化函数
 * @returns 冲突结果和采用请求投影
 */
export function createConflictSelection(
  stats: TGApp.App.RecordSync.ImportStats | null,
  draft: TGApp.App.RecordSync.ConflictDraft,
  formatUid: (value: string | number) => string,
): TGApp.App.RecordSync.ConflictSelection {
  if (stats === null) {
    return {
      records: [],
      groups: [],
      rows: [],
      adoptionOptions: [],
      selectedOptions: [],
      selectedRecords: [],
      selectedCount: 0,
      retainedCount: 0,
      baselines: {},
      scopeDescription: "",
    };
  }

  const records = stats.conflictDetails.map((detail) => toDisplayRecord(detail, formatUid));
  const groups = RecordSyncTables.flatMap((config) => {
    const total = stats[config.statKey].conflicts;
    if (total <= 0) return [];
    return [
      {
        table: config.table,
        title: config.title,
        total,
        adoptable: config.adoptable && getBatchBaseline(stats, config.table) !== undefined,
      },
    ];
  });
  const rows = RecordSyncTables.map((config) => ({
    label: config.title,
    ...stats[config.statKey],
  }));
  const adoptionOptions: Array<TGApp.App.RecordSync.AdoptionOption> = RecordSyncTables.flatMap(
    (config) => {
      const baseline = getBatchBaseline(stats, config.table);
      const conflicts = stats[config.statKey].conflicts;
      if (
        !config.adoptable ||
        config.table === "GachaRecords" ||
        conflicts <= 0 ||
        baseline === undefined
      )
        return [];
      return [{ table: config.table, conflicts, baseline }];
    },
  );
  const selectedOptions = adoptionOptions.filter((option) =>
    draft.adoptedTypes.includes(option.table),
  );
  const selectedRecords = stats.conflictDetails.flatMap((detail) => {
    if (detail.table === "GachaRecords" || detail.recordBaseline === null) return [];
    const key = getConflictKey(detail);
    const displayRecord = records.find((record) => record.key === key);
    const decision =
      displayRecord === undefined
        ? getDefaultDecision(detail.table, draft)
        : getConflictDecision(displayRecord, draft);
    const defaultDecision = getDefaultDecision(detail.table, draft);
    if (decision === defaultDecision) return [];
    return [
      {
        table: detail.table,
        uid: detail.uid,
        id: detail.id,
        recordBaseline: detail.recordBaseline,
        decision,
      },
    ];
  });
  const selectedCount =
    selectedOptions.reduce((total, option) => total + option.conflicts, 0) +
    selectedRecords.reduce(
      (total, record) => total + (record.decision === "adoptSnapshot" ? 1 : -1),
      0,
    );
  const totalConflicts = groups.reduce((total, group) => total + group.total, 0);
  const baselines: TGApp.App.RecordSync.ConflictBaselines = {};
  for (const option of selectedOptions) baselines[option.table] = option.baseline;

  const bulkScope = selectedOptions.map((option) => {
    const kept = selectedRecords.filter(
      (record) => record.table === option.table && record.decision === "keepLocal",
    ).length;
    return `${getConflictTableLabel(option.table)}全部 ${option.conflicts} 条${
      kept > 0 ? `，其中 ${kept} 条保留本机` : ""
    }`;
  });
  const individualScope = adoptionOptions.flatMap((option) => {
    const adopted = selectedRecords.filter(
      (record) => record.table === option.table && record.decision === "adoptSnapshot",
    ).length;
    return adopted > 0 ? [`${getConflictTableLabel(option.table)}选中 ${adopted} 条`] : [];
  });

  return {
    records,
    groups,
    rows,
    adoptionOptions,
    selectedOptions,
    selectedRecords,
    selectedCount,
    retainedCount: totalConflicts - selectedCount,
    baselines,
    scopeDescription: [...bulkScope, ...individualScope].join("；"),
  };
}
