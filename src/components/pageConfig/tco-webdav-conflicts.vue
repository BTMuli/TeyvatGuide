<template>
  <section aria-label="冲突记录详情" class="sync-conflict-view">
    <header class="sync-conflict-toolbar">
      <div class="sync-conflict-scope-control">
        <label :for="scopeSelectId">处理范围</label>
        <select :id="scopeSelectId" :disabled="props.busy" :value="scopeKey" @change="changeScope">
          <option v-for="option in scopeOptions" :key="option.key" :value="option.key">
            {{ option.label }}
          </option>
        </select>
      </div>
      <div aria-label="当前范围的冲突处理方式" class="sync-conflict-scope-actions" role="group">
        <button
          v-for="option in decisionOptions"
          :key="option.decision"
          :aria-pressed="scopeState.decision === option.decision"
          :disabled="props.busy || isDecisionDisabled(option.decision)"
          type="button"
          @click="setScopeDecision(option.decision)"
        >
          {{ option.label }}
        </button>
      </div>
      <span
        v-if="scopeState.total > 0 && scopeState.decision === null"
        class="sync-conflict-scope-status"
      >
        混合选择
      </span>
      <p v-else-if="scopeDisabledReason !== ''" class="sync-conflict-scope-note">
        {{ scopeDisabledReason }}
      </p>
    </header>

    <div class="sync-conflict-workspace">
      <aside class="sync-conflict-index">
        <div class="sync-conflict-index-heading">
          <h3>冲突记录</h3>
          <span>{{ allScopeState.total }} 条</span>
        </div>
        <p v-if="omittedCount > 0" class="sync-conflict-omitted">
          其中 {{ omittedCount }} 条未展示。
        </p>
        <div v-if="groupedRecords.length > 0" class="sync-conflict-groups">
          <section
            v-for="item in groupedRecords"
            :key="item.group.table"
            class="sync-conflict-group"
          >
            <header class="sync-conflict-group-heading">
              <button
                :aria-current="selectedTable === item.group.table ? 'true' : undefined"
                :class="{ 'is-selected': selectedTable === item.group.table }"
                :title="item.group.title"
                class="sync-conflict-group-button"
                type="button"
                @click="selectGroup(item.group.table)"
              >
                <strong>{{ item.group.title }}</strong>
                <span>{{ item.group.total }} 条</span>
              </button>
            </header>
            <p
              v-if="hiddenCount(item.group, item.records.length) > 0"
              class="sync-conflict-group-hidden"
            >
              含 {{ hiddenCount(item.group, item.records.length) }} 条未展示记录
            </p>
            <nav
              v-if="item.records.length > 0"
              :aria-label="`${item.group.title}冲突记录`"
              class="sync-conflict-record-list"
            >
              <button
                v-for="record in item.records"
                :key="record.key"
                :aria-pressed="record.key === selectedKey"
                class="sync-conflict-record-button"
                type="button"
                @click="selectRecord(record.key)"
              >
                <span class="sync-conflict-record-button-title">{{ record.identity }}</span>
                <span class="sync-conflict-record-button-meta">
                  <span>{{ decisionLabel(record) }}</span>
                  <strong>{{ record.changes.length }} 项</strong>
                </span>
              </button>
            </nav>
            <p v-else class="sync-conflict-group-empty">本次未返回可展示明细。</p>
          </section>
        </div>
        <p v-else class="sync-conflict-empty">本次未返回可展示的冲突明细。</p>
      </aside>

      <article v-if="selectedRecord !== undefined" class="sync-conflict-detail">
        <header class="sync-conflict-detail-heading">
          <div class="sync-conflict-detail-title">
            <h3>{{ selectedRecord.title }} · {{ selectedRecord.identity }}</h3>
            <span>{{ selectedRecord.changes.length }} 个字段不同</span>
          </div>
        </header>

        <div class="sync-conflict-fields-wrap">
          <div class="sync-conflict-meta">
            <span>{{ selectedRecord.identityLabel }}：{{ selectedRecord.identity }}</span>
            <span>UID：{{ selectedRecord.uid }}</span>
            <span>时间：{{ selectedRecord.time }}</span>
          </div>
          <table v-if="hasComparableValues" class="sync-conflict-fields">
            <thead>
              <tr>
                <th scope="col">不同字段</th>
                <th scope="col">本机</th>
                <th scope="col">快照</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="change in selectedRecord.changes" :key="change.field">
                <th scope="row">{{ change.field }}</th>
                <template v-if="change.values !== undefined">
                  <td>{{ change.values.local }}</td>
                  <td>{{ change.values.snapshot }}</td>
                </template>
                <td v-else class="sync-conflict-hidden-value" colspan="2">未展示详细值</td>
              </tr>
            </tbody>
          </table>
          <ul v-else class="sync-conflict-field-list">
            <li v-for="change in selectedRecord.changes" :key="change.field">
              <strong>{{ change.field }}</strong>
              <span>本机与快照内容不同</span>
            </li>
          </ul>
        </div>
      </article>
      <section v-else-if="selectedGroup !== undefined" class="sync-conflict-group-detail-empty">
        <h3>{{ selectedGroup.group.title }}</h3>
        <p>{{ selectedGroup.group.total }} 条冲突未返回可展示明细。</p>
      </section>
      <p v-else class="sync-conflict-detail-empty">
        {{ omittedCount > 0 ? "本次未返回可展示的冲突明细。" : "没有冲突记录。" }}
      </p>
    </div>
  </section>
</template>

<script lang="ts" setup>
import {
  applyConflictDecision,
  getConflictDecision,
  getConflictScopeState,
} from "@utils/sync/conflicts.js";
import { computed, ref, useId, watch } from "vue";

/**
 * 冲突详情视图参数。
 * @since Beta v0.14.2
 */
type SyncConflictViewProps = {
  records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>;
  groups: Array<TGApp.App.RecordSync.ConflictDisplayGroup>;
  omitted?: number;
  busy: boolean;
};

/** 冲突分组及其已展示记录。 @since Beta v0.14.2 */
type GroupedConflictRecords = {
  group: TGApp.App.RecordSync.ConflictDisplayGroup;
  records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>;
};

/** 处理范围选择项。 @since Beta v0.14.2 */
type ConflictScopeOption = {
  key: TGApp.App.RecordSync.ConflictTarget["scope"];
  label: string;
};

const decisionOptions = <const>[
  { decision: "keepLocal", label: "保留本机" },
  { decision: "adoptSnapshot", label: "采用快照" },
];

const props = defineProps<SyncConflictViewProps>();
const adoptedTypes = defineModel<Array<TGApp.App.RecordSync.ConflictChallengeTable>>(
  "adoptedTypes",
  {
    required: true,
  },
);
const decisions = defineModel<Record<string, TGApp.App.RecordSync.ConflictDecision>>("decisions", {
  required: true,
});
const scopeSelectId = useId();
const initialRecord = props.records[0];
const selectedTable = ref<TGApp.App.RecordSync.ConflictDisplayTable>(
  initialRecord?.table ?? props.groups[0]?.table ?? "GachaRecords",
);
const selectedKey = ref<string>("");
const scopeMode = ref<TGApp.App.RecordSync.ConflictTarget["scope"]>(
  initialRecord === undefined ? "group" : "record",
);
const scopeTarget = computed<TGApp.App.RecordSync.ConflictTarget>(() =>
  scopeMode.value === "all"
    ? { scope: "all" }
    : scopeMode.value === "group"
      ? { scope: "group", table: selectedTable.value }
      : selectedKey.value === ""
        ? { scope: "group", table: selectedTable.value }
        : { scope: "record", key: selectedKey.value },
);
const draft = computed<TGApp.App.RecordSync.ConflictDraft>(() => ({
  adoptedTypes: adoptedTypes.value,
  decisions: decisions.value,
}));
const groupedRecords = computed<Array<GroupedConflictRecords>>(() =>
  props.groups.map((group) => ({
    group,
    records: props.records.filter((record) => record.table === group.table),
  })),
);
const recordKeys = computed<Array<string>>(() => props.records.map((record) => record.key));
const selectedGroup = computed<GroupedConflictRecords | undefined>(() =>
  groupedRecords.value.find((item) => item.group.table === selectedTable.value),
);
const selectedRecord = computed<TGApp.App.RecordSync.ConflictDisplayRecord | undefined>(() =>
  props.records.find((record) => record.key === selectedKey.value),
);
const hasComparableValues = computed<boolean>(
  () => selectedRecord.value?.changes.some((change) => change.values !== undefined) ?? false,
);
const omittedCount = computed<number>(
  () =>
    props.omitted ??
    props.groups.reduce(
      (total, group) =>
        total +
        hiddenCount(group, props.records.filter((record) => record.table === group.table).length),
      0,
    ),
);
const allScopeState = computed<TGApp.App.RecordSync.ConflictScopeState>(() =>
  getConflictScopeState(props.records, props.groups, draft.value, { scope: "all" }),
);
const scopeState = computed<TGApp.App.RecordSync.ConflictScopeState>(() =>
  getConflictScopeState(props.records, props.groups, draft.value, scopeTarget.value),
);
const scopeOptions = computed<Array<ConflictScopeOption>>(() => {
  const options: Array<ConflictScopeOption> = [
    {
      key: "all",
      label: `全部冲突 · ${allScopeState.value.total} 条`,
    },
    {
      key: "group",
      label: `当前类型 · ${selectedGroup.value?.group.title ?? "当前类型"} · ${
        selectedGroup.value?.group.total ?? 0
      } 条`,
    },
  ];
  if (selectedRecord.value !== undefined) {
    options.push({
      key: "record",
      label: `当前记录 · ${selectedRecord.value.identity} · 1 条`,
    });
  }
  return options;
});
const scopeKey = computed<string>(() => scopeMode.value);
const scopeDisabledReason = computed<string>(() => {
  if (scopeState.value.total === 0 || scopeState.value.canAdopt) return "";
  const target = scopeTarget.value;
  if (target.scope === "record") {
    const record = props.records.find((item) => item.key === target.key);
    if (record?.table === "GachaRecords") return "祈愿记录只保留本机";
    return "该记录暂不支持逐条处理，可选择当前类型";
  }
  if (target.scope === "group") {
    const group = props.groups.find((item) => item.table === target.table);
    if (group?.table === "GachaRecords") return "祈愿记录只保留本机";
    if (group?.adoptable === false) return "该类型暂不支持采用快照";
  }
  return "";
});

watch(
  [groupedRecords, recordKeys],
  ([groups, keys]) => {
    let nextGroup = groups.find((item) => item.group.table === selectedTable.value);
    if (nextGroup === undefined) {
      selectedTable.value = groups[0]?.group.table ?? "GachaRecords";
      nextGroup = groups.find((item) => item.group.table === selectedTable.value);
    }
    const selectedRecordInGroup = nextGroup?.records.some(
      (record) => record.key === selectedKey.value,
    );
    if (!keys.includes(selectedKey.value) || !selectedRecordInGroup) {
      selectedKey.value = nextGroup?.records[0]?.key ?? "";
    }
  },
  { immediate: true },
);

watch(
  [groupedRecords, recordKeys, selectedTable, selectedKey],
  () => {
    if (scopeMode.value === "record" && selectedKey.value === "") scopeMode.value = "group";
    if (scopeMode.value === "group" && selectedGroup.value === undefined) scopeMode.value = "all";
  },
  { immediate: true },
);

function selectGroup(table: TGApp.App.RecordSync.ConflictDisplayTable): void {
  const group = groupedRecords.value.find((item) => item.group.table === table);
  if (group === undefined) return;
  selectedTable.value = table;
  const firstRecord = group.records[0];
  selectedKey.value = firstRecord?.key ?? "";
  if (firstRecord === undefined && scopeMode.value === "record") scopeMode.value = "group";
}

function selectRecord(key: string): void {
  const record = props.records.find((item) => item.key === key);
  if (record === undefined) return;
  selectedTable.value = record.table;
  selectedKey.value = key;
}

function changeScope(event: Event): void {
  if (props.busy) return;
  const target = event.target;
  if (!(target instanceof HTMLSelectElement)) return;
  if (target.value !== "all" && target.value !== "group" && target.value !== "record") return;
  scopeMode.value = target.value;
}

function isDecisionDisabled(decision: TGApp.App.RecordSync.ConflictDecision): boolean {
  return decision === "adoptSnapshot" ? !scopeState.value.canAdopt : !scopeState.value.canKeep;
}

function setScopeDecision(decision: TGApp.App.RecordSync.ConflictDecision): void {
  if (props.busy || isDecisionDisabled(decision)) return;
  const currentDraft = draft.value;
  const nextDraft = applyConflictDecision(
    props.records,
    props.groups,
    currentDraft,
    scopeTarget.value,
    decision,
  );
  if (areDraftsEqual(currentDraft, nextDraft)) return;
  adoptedTypes.value = nextDraft.adoptedTypes;
  decisions.value = nextDraft.decisions;
}

function areDraftsEqual(
  first: TGApp.App.RecordSync.ConflictDraft,
  second: TGApp.App.RecordSync.ConflictDraft,
): boolean {
  if (first.adoptedTypes.length !== second.adoptedTypes.length) return false;
  if (first.adoptedTypes.some((table, index) => table !== second.adoptedTypes[index])) return false;
  const firstKeys = Object.keys(first.decisions);
  const secondKeys = Object.keys(second.decisions);
  if (firstKeys.length !== secondKeys.length) return false;
  return firstKeys.every((key) => first.decisions[key] === second.decisions[key]);
}

function hiddenCount(group: TGApp.App.RecordSync.ConflictDisplayGroup, displayed: number): number {
  return Math.max(0, group.total - displayed);
}

function decisionLabel(record: TGApp.App.RecordSync.ConflictDisplayRecord): string {
  return getConflictDecision(record, draft.value) === "adoptSnapshot" ? "采用快照" : "本机保留";
}
</script>

<style lang="scss" scoped>
.sync-conflict-view {
  display: flex;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  gap: 12px;
}

.sync-conflict-toolbar {
  display: flex;
  min-width: 0;
  flex-shrink: 0;
  flex-wrap: wrap;
  align-items: center;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--common-shadow-1);
  gap: 8px 12px;
}

.sync-conflict-scope-control {
  display: flex;
  min-width: 220px;
  flex: 1 1 260px;
  align-items: center;
  gap: 8px;

  label {
    flex-shrink: 0;
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 16px;
  }

  select {
    min-width: 0;
    height: 32px;
    flex: 1;
    padding: 4px 8px;
    border: 1px solid var(--common-shadow-2);
    border-radius: 4px;
    background: var(--box-bg-1);
    color: var(--box-text-2);
    cursor: pointer;
    font: inherit;
    font-size: 12px;
    line-height: 20px;

    &:focus-visible {
      outline: none;
      border-color: transparent;
      background: var(--tgc-btn-1);
      box-shadow: none;
      color: var(--btn-text);
    }

    option {
      background: var(--box-bg-1);
      color: var(--box-text-2);
    }

    &:disabled {
      cursor: default;
      opacity: 0.6;
    }
  }
}

.sync-conflict-scope-actions {
  display: flex;
  min-width: 0;
  flex: 0 1 auto;
  align-items: stretch;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-1);
  overflow: hidden;

  button {
    min-width: 0;
    min-height: 32px;
    padding: 6px 8px;
    border: 0;
    border-inline-start: 1px solid var(--common-shadow-1);
    border-radius: 0;
    background: transparent;
    color: var(--box-text-2);
    cursor: pointer;
    font-size: 12px;
    line-height: 18px;
    white-space: nowrap;

    &:first-child {
      border-inline-start: 0;
    }

    &:hover:not(:disabled) {
      background: var(--box-bg-4);
      color: var(--common-text-title);
    }

    &[aria-pressed="true"] {
      background: var(--tgc-btn-1);
      color: var(--btn-text);
    }

    &:focus-visible {
      position: relative;
      z-index: 1;
      outline: 2px solid var(--common-text-title);
      outline-offset: -2px;
    }

    &[aria-pressed="true"]:focus-visible {
      outline-color: var(--btn-text);
    }

    &:disabled {
      cursor: default;
      opacity: 0.6;
    }
  }
}

.sync-conflict-scope-status,
.sync-conflict-scope-note {
  flex-shrink: 0;
  margin: 0;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.sync-conflict-scope-note {
  flex-basis: 100%;
}

.sync-conflict-workspace {
  display: flex;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  flex: 1;
  gap: 12px;
}

.sync-conflict-index,
.sync-conflict-detail,
.sync-conflict-group-detail-empty {
  min-width: 0;
  min-height: 0;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
}

.sync-conflict-index {
  display: flex;
  overflow: hidden auto;
  width: min(220px, 32%);
  flex: 0 0 auto;
  flex-direction: column;
  padding: 12px;
  scrollbar-gutter: stable;
}

.sync-conflict-index-heading {
  display: flex;
  flex-shrink: 0;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;

  h3 {
    min-width: 0;
    padding: 0;
    margin: 0;
    color: var(--common-text-title);
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
  }

  > span {
    flex-shrink: 0;
    color: var(--box-text-4);
    font-size: 12px;
    line-height: 16px;
  }
}

.sync-conflict-omitted,
.sync-conflict-empty {
  flex-shrink: 0;
  padding: 8px 0 0;
  margin: 0;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  overflow-wrap: anywhere;
}

.sync-conflict-groups {
  display: flex;
  min-width: 0;
  flex-direction: column;
  padding-top: 12px;
  gap: 12px;
}

.sync-conflict-group {
  min-width: 0;
}

.sync-conflict-group-heading {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: stretch;
  gap: 4px;
}

.sync-conflict-group-button {
  display: flex;
  min-width: 0;
  width: 100%;
  align-items: baseline;
  justify-content: space-between;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  color: var(--common-text-title);
  cursor: pointer;
  gap: 6px;
  text-align: start;

  strong {
    min-width: 0;
    overflow: hidden;
    font-size: 12px;
    font-weight: 600;
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  span {
    flex-shrink: 0;
    color: var(--box-text-4);
    font-size: 11px;
    line-height: 16px;
  }

  &:hover {
    background: color-mix(in srgb, var(--app-page-content) 6%, var(--box-bg-1));
  }

  &:focus-visible {
    outline: 1px solid var(--app-page-content);
    outline-offset: -1px;
  }

  &[aria-current="true"],
  &.is-selected {
    background: color-mix(in srgb, var(--app-page-content) 12%, var(--box-bg-1));
  }
}

.sync-conflict-group-hidden {
  padding: 4px 8px 0;
  margin: 0;
  color: var(--box-text-4);
  font-size: 10px;
  line-height: 14px;
}

.sync-conflict-group-empty {
  padding: 4px 8px 0;
  margin: 0;
  color: var(--box-text-4);
  font-size: 10px;
  line-height: 14px;
}

.sync-conflict-record-list {
  display: flex;
  min-width: 0;
  flex-direction: column;
  padding: 8px 0 0;
  margin: 0;
  gap: 4px;
}

.sync-conflict-record-button {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: stretch;
  padding: 8px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  color: var(--box-text-2);
  cursor: pointer;
  gap: 4px;
  text-align: start;

  &:hover {
    background: color-mix(in srgb, var(--app-page-content) 6%, var(--box-bg-1));
  }

  &:focus-visible {
    outline: 1px solid var(--app-page-content);
    outline-offset: -1px;
  }

  &[aria-pressed="true"] {
    background: color-mix(in srgb, var(--app-page-content) 12%, var(--box-bg-1));
    color: var(--common-text-title);
  }
}

.sync-conflict-record-button-title {
  min-width: 0;
  font-size: 13px;
  font-weight: 600;
  line-height: 18px;
  overflow-wrap: anywhere;
}

.sync-conflict-record-button-meta {
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  color: var(--box-text-4);
  font-size: 11px;
  gap: 8px;
  line-height: 16px;

  span {
    overflow: hidden;
    min-width: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  strong {
    flex-shrink: 0;
    color: var(--box-text-2);
    font-size: 12px;
    font-weight: 600;
  }
}

.sync-conflict-detail {
  display: flex;
  overflow: hidden;
  flex: 1;
  flex-direction: column;
  padding: 16px;
}

.sync-conflict-detail-heading {
  display: flex;
  min-width: 0;
  flex-shrink: 0;
  align-items: flex-start;
  justify-content: space-between;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--common-shadow-1);
  gap: 12px;
}

.sync-conflict-detail-title {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 2px;

  h3 {
    min-width: 0;
    padding: 0;
    margin: 0;
    color: var(--common-text-title);
    font-size: 18px;
    font-weight: 600;
    line-height: 24px;
    overflow-wrap: anywhere;
  }

  > span {
    color: var(--box-text-4);
    font-size: 11px;
    line-height: 16px;
  }
}

.sync-conflict-meta {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  padding: 8px 0 12px;
  margin: 0;
  color: var(--box-text-4);
  font-size: 11px;
  gap: 4px 12px;
  line-height: 16px;

  span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
}

.sync-conflict-fields-wrap {
  overflow: auto;
  min-width: 0;
  min-height: 0;
  flex: 1;
  scrollbar-gutter: stable both-edges;
}

.sync-conflict-fields {
  width: 100%;
  border-collapse: collapse;
  color: var(--box-text-2);
  font-size: 13px;
  line-height: 20px;
  table-layout: fixed;

  th,
  td {
    padding: 8px;
    border-bottom: 1px solid var(--common-shadow-1);
    overflow-wrap: anywhere;
    text-align: start;
    vertical-align: top;
  }

  thead {
    position: sticky;
    z-index: 1;
    top: 0;
    background: var(--box-bg-4);
  }

  thead th {
    color: var(--box-text-2);
    font-weight: 600;
  }

  tbody th {
    color: var(--common-text-title);
    font-weight: 600;
  }
}

.sync-conflict-hidden-value {
  color: var(--box-text-4);
  font-size: 12px;
}

.sync-conflict-field-list {
  padding: 0;
  margin: 0;
  list-style: none;

  li {
    display: flex;
    min-width: 0;
    align-items: baseline;
    justify-content: space-between;
    padding: 8px 0;
    border-bottom: 1px solid var(--common-shadow-1);
    gap: 12px;

    strong {
      min-width: 0;
      color: var(--common-text-title);
      font-size: 13px;
      font-weight: 600;
      line-height: 20px;
      overflow-wrap: anywhere;
    }

    span {
      flex-shrink: 0;
      color: var(--box-text-4);
      font-size: 12px;
      line-height: 18px;
    }
  }
}

.sync-conflict-group-detail-empty,
.sync-conflict-detail-empty {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex: 1;
  align-items: center;
  justify-content: center;
  padding: 24px;
  margin: 0;
  color: var(--box-text-4);
  text-align: center;
}

.sync-conflict-group-detail-empty {
  flex-direction: column;
  gap: 4px;

  h3,
  p {
    margin: 0;
  }

  h3 {
    color: var(--common-text-title);
    font-size: 16px;
    font-weight: 600;
    line-height: 22px;
  }

  p {
    font-size: 12px;
    line-height: 16px;
  }
}

@media (width <= 560px) {
  .sync-conflict-index {
    width: auto;
    max-height: 36%;
    flex: 0 1 auto;
  }

  .sync-conflict-workspace {
    flex-direction: column;
  }

  .sync-conflict-scope-control,
  .sync-conflict-scope-actions {
    width: 100%;
    flex-basis: 100%;
  }

  .sync-conflict-scope-control {
    min-width: 0;
  }

  .sync-conflict-scope-actions {
    button {
      flex: 1 1 0;
    }
  }

  .sync-conflict-detail,
  .sync-conflict-group-detail-empty,
  .sync-conflict-detail-empty {
    flex: 1 1 auto;
  }
}

@media (width <= 380px) {
  .sync-conflict-detail {
    padding: 12px;
  }
}
</style>
