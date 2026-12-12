<template>
  <div class="tco-webdav-history">
    <div class="tco-webdav-history-toolbar">
      <slot name="heading" />
      <button
        v-if="props.ids.length > 0"
        :aria-controls="manualSectionId"
        :aria-expanded="manualInputVisible"
        :disabled="props.busy"
        class="tco-webdav-history-manual-link tg-text-button"
        type="button"
        @click="toggleManualInput"
      >
        <v-icon aria-hidden="true" icon="mdi-identifier" size="18" />
        {{ manualInputVisible ? "收起 ID 输入" : "通过 ID 拉取" }}
      </button>
      <nav v-if="props.total > 0" aria-label="历史快照分页" class="tco-webdav-history-pagination">
        <button
          :disabled="props.busy || props.page <= 1"
          aria-label="上一页"
          class="tco-webdav-history-page-button tg-icon-button"
          title="上一页"
          type="button"
          @click="changePage(props.page - 1)"
        >
          <v-icon aria-hidden="true" icon="mdi-chevron-left" size="20" />
        </button>
        <span aria-live="polite">{{ props.page }} / {{ totalPageCount }}</span>
        <button
          :disabled="props.busy || props.page >= totalPageCount"
          aria-label="下一页"
          class="tco-webdav-history-page-button tg-icon-button"
          title="下一页"
          type="button"
          @click="changePage(props.page + 1)"
        >
          <v-icon aria-hidden="true" icon="mdi-chevron-right" size="20" />
        </button>
      </nav>
    </div>
    <slot name="feedback" />
    <form
      v-show="manualInputVisible"
      :id="manualSectionId"
      class="tco-webdav-history-manual"
      @submit.prevent="pullManual"
    >
      <label :for="manualInputId">快照 ID</label>
      <div class="tco-webdav-history-manual-controls">
        <input
          :id="manualInputId"
          v-model="model"
          :disabled="props.busy"
          autocomplete="off"
          class="tco-webdav-history-input"
          placeholder="完整快照 ID"
          type="text"
        />
        <button
          :aria-busy="manualPullLoading ? 'true' : undefined"
          :disabled="!canPullManual"
          class="tco-webdav-history-manual-submit tg-text-button"
          type="submit"
        >
          <v-progress-circular
            v-if="manualPullLoading"
            aria-hidden="true"
            indeterminate
            size="14"
            tag="span"
            width="2"
          />
          <span>拉取</span>
        </button>
      </div>
    </form>
    <div v-if="props.metadataError !== ''" class="tco-webdav-history-metadata-error" role="alert">
      <span>{{ props.metadataError }}</span>
      <button
        :disabled="props.busy || props.metadataLoading"
        class="tg-text-button"
        type="button"
        @click="retryMetadata"
      >
        重试
      </button>
    </div>
    <ul v-if="historyRows.length > 0" class="tco-webdav-history-list">
      <li v-for="row in historyRows" :key="row.snapshotId" class="tco-webdav-history-card">
        <v-icon aria-hidden="true" class="tco-webdav-history-icon" icon="mdi-history" size="20" />
        <div class="tco-webdav-history-main">
          <div class="tco-webdav-history-heading">
            <span class="tco-webdav-history-id" :title="row.snapshotId">
              {{ shortSnapshotId(row.snapshotId) }}
            </span>
            <span v-if="row.snapshotId === props.currentId" class="tco-webdav-history-current">
              当前
            </span>

            <div class="tco-webdav-history-row-actions">
              <span
                v-if="props.metadataLoading && row.summary === undefined"
                class="tco-webdav-history-metadata-pending"
              >
                <v-progress-circular
                  aria-hidden="true"
                  indeterminate
                  size="14"
                  tag="span"
                  width="2"
                />
                读取摘要…
              </span>
              <span v-else class="tco-webdav-history-modified">
                {{ formatModifiedAt(row.summary?.modifiedAt) }}
              </span>
              <button
                :disabled="props.busy"
                aria-label="复制快照 ID"
                class="tco-webdav-history-copy tg-icon-button"
                title="复制快照 ID"
                type="button"
                @click="copySnapshotId(row.snapshotId)"
              >
                <v-icon aria-hidden="true" icon="mdi-content-copy" size="16" />
              </button>
              <button
                :aria-busy="isListLoading(row.snapshotId) ? 'true' : undefined"
                :disabled="props.busy"
                aria-label="拉取此快照"
                class="tco-webdav-history-pull tg-icon-button"
                title="拉取此快照"
                type="button"
                @click="pullFromList(row.snapshotId)"
              >
                <v-progress-circular
                  v-if="isListLoading(row.snapshotId)"
                  aria-hidden="true"
                  indeterminate
                  size="18"
                  tag="span"
                  width="2"
                />
                <v-icon v-else aria-hidden="true" icon="mdi-cloud-download-outline" size="20" />
              </button>
            </div>
          </div>
          <div class="tco-webdav-history-data">
            <span
              v-if="props.metadataLoading && row.summary === undefined"
              aria-hidden="true"
              class="tco-webdav-history-metadata-placeholder"
            />
            <template v-else-if="row.summary?.error">
              <span class="tco-webdav-history-row-error">摘要读取失败</span>
              <button
                :disabled="props.busy || props.metadataLoading"
                class="tg-text-button"
                type="button"
                @click="retryMetadata"
              >
                重试
              </button>
            </template>
            <template v-else-if="row.summary !== undefined">
              <template v-if="row.summary.counts !== null">
                <span class="tco-webdav-history-data-item">
                  <span>祈愿</span>
                  <strong>{{ row.summary.counts.gachaRecords }}</strong>
                </span>
                <span class="tco-webdav-history-data-item">
                  <span>深渊</span>
                  <strong>{{ row.summary.counts.spiralAbyss }}</strong>
                </span>
                <span class="tco-webdav-history-data-item">
                  <span>剧诗</span>
                  <strong>{{ row.summary.counts.roleCombat }}</strong>
                </span>
                <span class="tco-webdav-history-data-item">
                  <span>危战</span>
                  <strong>{{ row.summary.counts.hardChallenge }}</strong>
                </span>
              </template>
              <button
                v-else
                :disabled="props.busy"
                class="tg-text-button"
                type="button"
                @click="emits('counts', row.snapshotId)"
              >
                {{ props.loadingCountsId === row.snapshotId ? "读取中…" : "查看统计" }}
              </button>
              <span class="tco-webdav-history-data-item">
                <span>大小</span>
                <strong>{{ formatByteLength(row.summary.byteLength) }}</strong>
              </span>
            </template>
            <span v-else>摘要不可用</span>
          </div>
        </div>
      </li>
    </ul>
  </div>
</template>

<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { computed, ref, useId } from "vue";

/**
 * WebDAV 历史快照页参数。
 * @since Beta v0.14.2
 */
type TcoWebdavHistoryProps = {
  ids: Array<string>;
  currentId: string | null;
  busy: boolean;
  loadingId: string | null;
  summaries: Array<TGApp.App.RecordSync.SnapshotSummary>;
  metadataLoading: boolean;
  loadingCountsId: string | null;
  metadataError: string;
  page: number;
  total: number;
  pageSize: number;
};

/**
 * 历史快照页事件。
 * @since Beta v0.14.2
 */
type TcoWebdavHistoryEmits = {
  pull: [snapshotId: string];
  page: [page: number];
  retry: [];
  counts: [snapshotId: string];
};

/**
 * 历史快照页的一行候选及其摘要。
 * @since Beta v0.14.2
 */
type TcoWebdavHistoryRow = {
  snapshotId: string;
  summary: TGApp.App.RecordSync.SnapshotSummary | undefined;
};

/** 历史页共用工具栏和结果反馈。 @since Beta v0.14.2 */
type TcoWebdavHistorySlots = {
  heading(): unknown;
  feedback?(): unknown;
};

defineSlots<TcoWebdavHistorySlots>();

const props = defineProps<TcoWebdavHistoryProps>();
const emits = defineEmits<TcoWebdavHistoryEmits>();
const model = defineModel<string>({ required: true });
const manualInputId = useId();
const manualSectionId = useId();
const manualExpanded = ref<boolean>(false);
const pullOrigin = ref<"list" | "manual" | null>(null);
const snapshotDateFormatter = new Intl.DateTimeFormat("zh-CN", {
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
});

const historyRows = computed<Array<TcoWebdavHistoryRow>>(() =>
  props.ids.map((snapshotId) => ({
    snapshotId,
    summary: props.summaries.find((summary) => summary.snapshotId === snapshotId),
  })),
);
const manualInputVisible = computed<boolean>(() => props.ids.length === 0 || manualExpanded.value);
const canPullManual = computed<boolean>(() => !props.busy && model.value.trim() !== "");
const manualPullLoading = computed<boolean>(
  () => props.busy && props.loadingId === model.value.trim() && pullOrigin.value === "manual",
);
const totalPageCount = computed<number>(() =>
  Math.max(1, Math.ceil(Math.max(0, props.total) / Math.max(1, props.pageSize))),
);

function shortSnapshotId(snapshotId: string): string {
  return `${snapshotId.slice(0, 8)}…${snapshotId.slice(-8)}`;
}

function formatModifiedAt(modifiedAt: string | null | undefined): string {
  if (!modifiedAt) return "时间未知";
  const timestamp = Date.parse(modifiedAt);
  if (!Number.isFinite(timestamp)) return "时间未知";
  return "修改于 " + snapshotDateFormatter.format(timestamp);
}

function formatByteLength(byteLength: number | null): string {
  if (byteLength === null || !Number.isFinite(byteLength) || byteLength < 0) return "未知";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = byteLength;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  if (unitIndex === 0) return Math.round(value) + " " + units[unitIndex];
  return value.toFixed(value >= 10 ? 0 : 1) + " " + units[unitIndex];
}

function isListLoading(snapshotId: string): boolean {
  return props.busy && props.loadingId === snapshotId.trim() && pullOrigin.value === "list";
}

async function copySnapshotId(snapshotId: string): Promise<void> {
  if (props.busy) return;
  try {
    await navigator.clipboard.writeText(snapshotId);
    showSnackbar.success("已复制快照 ID");
  } catch {
    showSnackbar.error("复制失败，可选中快照 ID 手动复制。");
  }
}

function toggleManualInput(): void {
  if (props.busy) return;
  manualExpanded.value = !manualExpanded.value;
}

function retryMetadata(): void {
  if (props.busy || props.metadataLoading) return;
  emits("retry");
}

function changePage(page: number): void {
  if (props.busy || page < 1 || page > totalPageCount.value || page === props.page) return;
  emits("page", page);
}

function pullFromList(snapshotId: string): void {
  if (props.busy) return;
  const normalizedId = snapshotId.trim();
  if (normalizedId === "") return;
  pullOrigin.value = "list";
  emits("pull", normalizedId);
}

function pullManual(): void {
  if (props.busy) return;
  const normalizedId = model.value.trim();
  if (normalizedId === "") return;
  pullOrigin.value = "manual";
  emits("pull", normalizedId);
}
</script>

<style lang="scss" scoped>
.tco-webdav-history {
  display: flex;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  gap: 12px;
}

.tco-webdav-history-toolbar {
  display: flex;
  flex-shrink: 0;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 16px;
}

.tco-webdav-history-pagination {
  display: flex;
  align-items: center;
  color: var(--box-text-4);
  font-size: 12px;
  gap: 8px;
  line-height: 20px;
  margin-inline-start: auto;
}

.tco-webdav-history-page-button,
.tco-webdav-history-copy,
.tco-webdav-history-pull {
  width: 32px;
  height: 32px;
  flex: 0 0 32px;
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-2);
}

.tco-webdav-history-page-button:hover:not(:disabled) {
  background: var(--box-bg-3);
}

.tco-webdav-history-copy {
  width: 28px;
  height: 28px;
  flex-basis: 28px;
}

.tco-webdav-history-pull {
  align-self: center;
}

.tco-webdav-history-manual-link {
  min-height: 32px;
  padding: 4px 8px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
  font-size: 12px;
  gap: 8px;
  line-height: 20px;

  &:hover:not(:disabled) {
    background: var(--box-bg-3);
  }
}

.tco-webdav-history-metadata-error {
  display: flex;
  min-width: 0;
  flex-shrink: 0;
  align-items: center;
  color: var(--box-text-5);
  font-size: 12px;
  gap: 8px;
  line-height: 20px;

  > span {
    min-width: 0;
    flex: 1;
    overflow-wrap: anywhere;
  }
}

.tco-webdav-history-list {
  display: flex;
  overflow: hidden auto;
  min-width: 0;
  min-height: 0;
  flex: 1 1 auto;
  flex-direction: column;
  padding: 0 4px 0 0;
  margin: 0;
  gap: 12px;
  list-style: none;
}

.tco-webdav-history-icon {
  flex-shrink: 0;
  color: var(--box-text-4);
  margin-block-start: 4px;
}

.tco-webdav-history-main {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 8px;
}

.tco-webdav-history-heading {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.tco-webdav-history-id {
  overflow: hidden;
  min-width: 0;
  color: var(--common-text-title);
  font-family: var(--font-text);
  font-size: 14px;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tco-webdav-history-current {
  flex-shrink: 0;
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--box-bg-2);
  color: var(--box-text-3);
  font-size: 12px;
  line-height: 16px;
}

.tco-webdav-history-row-actions {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
  margin-inline-start: auto;
}

.tco-webdav-history-modified {
  overflow: hidden;
  min-width: 0;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tco-webdav-history-modified,
.tco-webdav-history-metadata-pending {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 20px;
}

.tco-webdav-history-metadata-pending {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.tco-webdav-history-data {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  color: var(--box-text-4);
  font-size: 12px;
  gap: 8px;
  line-height: 16px;
}

.tco-webdav-history-data-item {
  display: inline-flex;
  align-items: center;
  padding: 4px 8px;
  border-radius: 999px;
  background: var(--box-bg-2);
  gap: 8px;
  white-space: nowrap;

  strong {
    color: var(--box-text-2);
    font-weight: 600;
  }
}

.tco-webdav-history-row-error {
  color: var(--box-text-5);
}

.tco-webdav-history-metadata-placeholder {
  width: 160px;
  max-width: 100%;
  height: 24px;
  border-radius: 999px;
  background: var(--box-bg-2);
}

.tco-webdav-history-manual-controls {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
}

.tco-webdav-history-input {
  min-width: 0;
  height: 36px;
  box-sizing: border-box;
  flex: 1;
  padding: 8px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--app-page-bg);
  color: var(--box-text-2);
  font: inherit;
  font-size: 12px;
  outline: 0;

  &:focus-visible {
    border-color: var(--tgc-od-orange);
    outline: 1px solid var(--tgc-od-orange);
  }
}

.tco-webdav-history-manual-submit {
  min-width: 64px;
  height: 36px;
  align-items: center;
  justify-content: center;
  padding: 4px 8px;
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-2);
  font-size: 12px;
  gap: 8px;

  &:hover:not(:disabled) {
    background: var(--box-bg-3);
  }
}

.tco-webdav-history-card {
  display: flex;
  min-width: 0;
  flex: 0 0 auto;
  align-items: flex-start;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  gap: 12px;

  &:hover {
    background: var(--box-bg-2);

    .tco-webdav-history-copy,
    .tco-webdav-history-pull,
    .tco-webdav-history-current,
    .tco-webdav-history-data-item {
      background: var(--box-bg-1);
    }

    .tco-webdav-history-copy:hover:not(:disabled),
    .tco-webdav-history-pull:hover:not(:disabled) {
      background: var(--box-bg-3);
    }
  }
}

.tco-webdav-history-manual {
  display: flex;
  min-width: 0;
  flex-direction: column;
  flex-shrink: 0;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  gap: 4px;

  &:hover {
    background: var(--box-bg-2);

    .tco-webdav-history-manual-submit {
      background: var(--box-bg-1);
    }

    .tco-webdav-history-manual-submit:hover:not(:disabled) {
      background: var(--box-bg-3);
    }
  }

  label {
    color: var(--box-text-4);
    font-size: 12px;
    line-height: 16px;
  }
}
</style>
