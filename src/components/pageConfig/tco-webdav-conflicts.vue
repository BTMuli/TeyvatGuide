<template>
  <section aria-label="冲突记录详情" class="sync-conflict-view">
    <aside class="sync-conflict-index">
      <div class="sync-conflict-index-heading">
        <h3>冲突记录</h3>
        <span>{{ props.records.length }}</span>
      </div>
      <p v-if="props.omitted > 0" class="sync-conflict-omitted">
        仅显示 {{ props.records.length }} 条，另有 {{ props.omitted }} 条未展示。
      </p>
      <nav
        v-if="props.records.length > 0"
        aria-label="冲突记录列表"
        class="sync-conflict-record-list"
      >
        <button
          v-for="record in props.records"
          :key="record.key"
          :aria-pressed="record.key === selectedKey"
          class="sync-conflict-record-button"
          type="button"
          @click="selectRecord(record.key)"
        >
          <span class="sync-conflict-record-button-title">{{ record.title }}</span>
          <span class="sync-conflict-record-button-meta">
            <span>{{ record.identity }}</span>
            <strong>{{ record.changes.length }}</strong>
          </span>
        </button>
      </nav>
      <p v-else class="sync-conflict-empty">没有可展示的冲突明细。</p>
    </aside>

    <article v-if="selectedRecord !== undefined" class="sync-conflict-detail">
      <header class="sync-conflict-detail-heading">
        <div class="sync-conflict-detail-title">
          <h3>{{ selectedRecord.title }}</h3>
        </div>
        <span class="sync-conflict-change-count">
          {{ selectedRecord.changes.length }} 个字段不同
        </span>
      </header>

      <div class="sync-conflict-fields-wrap">
        <dl class="sync-conflict-meta">
          <div>
            <dt>{{ selectedRecord.identityLabel }}</dt>
            <dd>{{ selectedRecord.identity }}</dd>
          </div>
          <div>
            <dt>快照 UID</dt>
            <dd>{{ selectedRecord.uid }}</dd>
          </div>
          <div>
            <dt>快照时间</dt>
            <dd>{{ selectedRecord.time }}</dd>
          </div>
        </dl>
        <table class="sync-conflict-fields">
          <thead>
            <tr>
              <th scope="col">不同字段</th>
              <th scope="col">本机（已保留）</th>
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
      </div>
    </article>
    <p v-else class="sync-conflict-detail-empty">
      {{ props.omitted > 0 ? "本次未返回可展示的冲突明细。" : "没有冲突记录。" }}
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
  omitted: number;
};

const props = defineProps<SyncConflictViewProps>();
const selectedKey = ref<string>("");
const recordKeys = computed<Array<string>>(() => props.records.map((record) => record.key));
const selectedRecord = computed<TGApp.App.RecordSync.ConflictDisplayRecord | undefined>(() =>
  props.records.find((record) => record.key === selectedKey.value),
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
  display: grid;
  padding: 12px 0;
  margin: 0;
  gap: 8px 16px;
  grid-template-columns: repeat(3, minmax(0, 1fr));

  > div {
    min-width: 0;
  }

  dt {
    color: var(--box-text-4);
    font-size: 11px;
    line-height: 16px;
  }

  dd {
    min-width: 0;
    padding: 0;
    margin: 2px 0 0;
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 18px;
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

  .sync-conflict-meta {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@media (width <= 380px) {
  .sync-conflict-meta {
    grid-template-columns: minmax(0, 1fr);
  }

  .sync-conflict-detail {
    padding: 12px;
  }
}
</style>
