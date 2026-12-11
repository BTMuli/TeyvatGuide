<template>
  <section aria-label="冲突记录详情" class="sync-conflict-view">
    <aside class="sync-conflict-index">
      <div class="sync-conflict-index-heading">
        <h3>冲突记录</h3>
        <span>{{ props.records.length }} 条</span>
      </div>
      <p v-if="omittedCount > 0" class="sync-conflict-omitted">
        另有 {{ omittedCount }} 条冲突未展示。
      </p>
      <div v-if="groupedRecords.length > 0" class="sync-conflict-groups">
        <section v-for="item in groupedRecords" :key="item.group.table" class="sync-conflict-group">
          <header class="sync-conflict-group-heading">
            <div class="sync-conflict-group-title">
              <strong>{{ item.group.title }}</strong>
              <span>{{ item.group.total }} 条</span>
            </div>
            <div v-if="item.group.adoptable" class="sync-conflict-group-actions">
              <button
                :aria-pressed="isUniformGroupDecision(item.group.table, item.records, true)"
                :disabled="props.busy"
                type="button"
                @click="setGroupDecision(item.group.table, true)"
              >
                采用全部
              </button>
              <button
                :aria-pressed="isUniformGroupDecision(item.group.table, item.records, false)"
                :disabled="props.busy"
                type="button"
                @click="setGroupDecision(item.group.table, false)"
              >
                保留全部
              </button>
            </div>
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
        <div class="sync-conflict-detail-actions">
          <button
            :aria-pressed="effectiveDecision(selectedRecord) === 'keepLocal'"
            :disabled="props.busy"
            type="button"
            @click="setRecordDecision(selectedRecord, 'keepLocal')"
          >
            保留本机
          </button>
          <button
            :aria-pressed="effectiveDecision(selectedRecord) === 'adoptSnapshot'"
            :disabled="props.busy || !selectedRecord.adoptable"
            :title="selectedRecord.adoptable ? undefined : '祈愿记录只保留本机'"
            type="button"
            @click="setRecordDecision(selectedRecord, 'adoptSnapshot')"
          >
            采用快照
          </button>
        </div>
      </header>

      <div v-if="selectedRecord !== undefined" class="sync-conflict-fields-wrap">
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
    <p v-else class="sync-conflict-detail-empty">
      {{ omittedCount > 0 ? "本次未返回可展示的冲突明细。" : "没有冲突记录。" }}
    </p>
  </section>
</template>

<script lang="ts" setup>
import { computed, ref, watch } from "vue";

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
const selectedKey = ref<string>("");
const recordKeys = computed<Array<string>>(() => props.records.map((record) => record.key));
const groupedRecords = computed<
  Array<{
    group: TGApp.App.RecordSync.ConflictDisplayGroup;
    records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>;
  }>
>(() =>
  props.groups.map((group) => ({
    group,
    records: props.records.filter((record) => record.table === group.table),
  })),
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

watch(
  recordKeys,
  (keys) => {
    if (!keys.includes(selectedKey.value)) selectedKey.value = keys[0] ?? "";
  },
  { immediate: true },
);

function selectRecord(key: string): void {
  if (recordKeys.value.includes(key)) selectedKey.value = key;
}

function effectiveDecision(
  record: TGApp.App.RecordSync.ConflictDisplayRecord,
): TGApp.App.RecordSync.ConflictDecision {
  if (decisions.value[record.key] !== undefined) return decisions.value[record.key];
  return record.table !== "GachaRecords" && adoptedTypes.value.includes(record.table)
    ? "adoptSnapshot"
    : "keepLocal";
}

function isGroupAdopted(table: TGApp.App.RecordSync.ConflictDisplayTable): boolean {
  return table !== "GachaRecords" && adoptedTypes.value.includes(table);
}

function isUniformGroupDecision(
  table: TGApp.App.RecordSync.ConflictDisplayTable,
  records: Array<TGApp.App.RecordSync.ConflictDisplayRecord>,
  adoptSnapshot: boolean,
): boolean {
  if (isGroupAdopted(table) !== adoptSnapshot) return false;
  const expected = adoptSnapshot ? "adoptSnapshot" : "keepLocal";
  return records.every((record) => effectiveDecision(record) === expected);
}

function hiddenCount(group: TGApp.App.RecordSync.ConflictDisplayGroup, displayed: number): number {
  return Math.max(0, group.total - displayed);
}

function decisionLabel(record: TGApp.App.RecordSync.ConflictDisplayRecord): string {
  return effectiveDecision(record) === "adoptSnapshot" ? "采用快照" : "本机保留";
}

function setRecordDecision(
  record: TGApp.App.RecordSync.ConflictDisplayRecord,
  decision: TGApp.App.RecordSync.ConflictDecision,
): void {
  if (props.busy || !record.adoptable) return;
  const defaultDecision = isGroupAdopted(record.table) ? "adoptSnapshot" : "keepLocal";
  const nextDecisions = { ...decisions.value };
  if (decision === defaultDecision) delete nextDecisions[record.key];
  else nextDecisions[record.key] = decision;
  decisions.value = nextDecisions;
}

function setGroupDecision(
  table: TGApp.App.RecordSync.ConflictDisplayTable,
  adoptSnapshot: boolean,
): void {
  if (props.busy || table === "GachaRecords") return;
  const nextAdoptedTypes = adoptedTypes.value.filter((item) => item !== table);
  if (adoptSnapshot) nextAdoptedTypes.push(table);
  adoptedTypes.value = nextAdoptedTypes;
  const nextDecisions = { ...decisions.value };
  for (const record of props.records) {
    if (record.table === table) delete nextDecisions[record.key];
  }
  decisions.value = nextDecisions;
}
</script>

<style lang="scss" scoped>
.sync-conflict-view {
  display: flex;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  flex: 1;
  gap: 12px;
}

.sync-conflict-index,
.sync-conflict-detail {
  min-width: 0;
  min-height: 0;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
}

.sync-conflict-index {
  display: flex;
  overflow: hidden auto;
  width: min(180px, 27%);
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
  gap: 16px;
}

.sync-conflict-group {
  min-width: 0;
}

.sync-conflict-group-heading {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: stretch;
  gap: 6px;
}

.sync-conflict-group-title {
  display: flex;
  min-width: 0;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px;

  strong {
    min-width: 0;
    color: var(--common-text-title);
    font-size: 12px;
    font-weight: 600;
    line-height: 16px;
    overflow-wrap: anywhere;
  }

  span {
    flex-shrink: 0;
    color: var(--box-text-4);
    font-size: 11px;
    line-height: 16px;
  }
}

.sync-conflict-group-actions {
  display: flex;
  min-width: 0;
  gap: 4px;

  button {
    min-width: 0;
    flex: 1 1 0;
    padding: 4px 2px;
    border: 1px solid var(--common-shadow-2);
    border-radius: 4px;
    background: var(--box-bg-1);
    color: var(--box-text-3);
    cursor: pointer;
    font-size: 10px;
    line-height: 14px;
    overflow-wrap: anywhere;

    &:hover:not(:disabled),
    &[aria-pressed="true"] {
      background: var(--box-bg-2);
      color: var(--common-text-title);
    }

    &:focus-visible {
      outline: 2px solid var(--tgc-od-orange);
      outline-offset: 1px;
    }

    &:disabled {
      cursor: default;
      opacity: 0.6;
    }
  }
}

.sync-conflict-group-hidden {
  padding: 4px 0 0;
  margin: 0;
  color: var(--box-text-4);
  font-size: 10px;
  line-height: 14px;
}

.sync-conflict-record-list {
  display: flex;
  min-width: 0;
  flex-direction: column;
  padding: 12px 0 0;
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
    background: var(--box-bg-2);
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 1px;
  }

  &[aria-pressed="true"] {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-2);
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
    color: var(--box-text-3);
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

.sync-conflict-detail-actions {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 4px;

  button {
    min-height: 32px;
    padding: 6px 8px;
    border: 1px solid var(--common-shadow-2);
    border-radius: 4px;
    background: var(--box-bg-1);
    color: var(--box-text-2);
    cursor: pointer;
    font-size: 12px;
    line-height: 18px;
    white-space: nowrap;

    &:hover:not(:disabled),
    &[aria-pressed="true"] {
      background: var(--box-bg-2);
      color: var(--common-text-title);
    }

    &:focus-visible {
      outline: 2px solid var(--tgc-od-orange);
      outline-offset: 1px;
    }

    &:disabled {
      cursor: default;
      opacity: 0.6;
    }
  }
}

.sync-conflict-change-count {
  flex-shrink: 0;
  padding: 4px 8px;
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-3);
  font-size: 12px;
  line-height: 16px;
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
    background: var(--box-bg-2);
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

@media (width <= 560px) {
  .sync-conflict-view {
    flex-direction: column;
  }

  .sync-conflict-index {
    width: auto;
    max-height: 36%;
    flex: 0 1 auto;
  }

  .sync-conflict-detail {
    flex: 1 1 auto;
  }

  .sync-conflict-detail-heading {
    flex-wrap: wrap;
  }

  .sync-conflict-detail-actions {
    width: 100%;

    button {
      flex: 1 1 0;
    }
  }
}

@media (width <= 380px) {
  .sync-conflict-detail {
    padding: 12px;
  }
}
</style>
