<template>
  <TopOverlay
    v-model="visible"
    :closeDisabled="navigationLocked"
    contentMaxHeight="none"
    panelHeight="min(480px, calc(100vh - 64px))"
    :outerClose="false"
    :showShare="false"
    :titleId
    closeAriaLabel="关闭跨设备同步"
    panelWidth="720px"
  >
    <template #icon>
      <v-icon icon="mdi-cloud-sync-outline" />
    </template>

    <template #header>
      <TcoWebdavSyncHeader />
    </template>

    <div
      :class="{
        'sync-content--history': historyView,
        'sync-content--result': resultView,
        'sync-content--directory': step === 2,
        'sync-content--connection': step === 1,
        'sync-content--operations': step === 3 && !historyView && !resultView,
      }"
      class="sync-content"
    >
      <TcoWebdavSyncResult v-if="step === 3 && resultView" />
      <TcoWebdavHistory
        v-else-if="step === 3 && historyView"
        v-model="historyId"
        class="sync-history-body"
        :ids="historyPageIds"
        :currentId="directoryScan?.snapshotId ?? null"
        :busy
        :loadingId="busyOperation === 'pull' && pullSource === 'history' ? historyId.trim() : null"
        :summaries="historySummaryCache"
        :loadingSummaryId
        :page="historyPage"
        :total="directoryScan?.historyIds.length ?? 0"
        :pageSize="historyPageSize"
        @pull="pullHistorySnapshot"
        @page="changeHistoryPage"
        @summary="loadHistorySummary"
      >
        <template #heading>
          <div class="sync-history-heading">
            <v-btn
              :disabled="navigationLocked"
              aria-label="返回同步"
              title="返回同步"
              class="sync-square-icon"
              icon="mdi-arrow-left"
              size="32"
              type="button"
              variant="tonal"
              @click="closeHistoryView"
            />
            <h3>历史快照</h3>
            <v-btn
              :disabled="busy || !canUseConnection"
              :loading="busyOperation === 'scan'"
              aria-label="刷新历史快照"
              title="刷新历史快照"
              icon="mdi-refresh"
              size="32"
              type="button"
              variant="text"
              @click="refreshRemoteDirectory"
            />
          </div>
        </template>
        <template #feedback>
          <p
            v-if="!directoryScan?.historyListed && !historyNotice"
            class="sync-result"
            role="status"
          >
            无法列出完整历史，可输入快照 ID 拉取。
          </p>
          <p v-if="pullError" class="sync-result" role="status">{{ pullError }}</p>
        </template>
      </TcoWebdavHistory>
      <template v-else>
        <TcoWebdavSyncConnection v-if="step === 1" />
        <TcoWebdavSyncDirectory v-else-if="step === 2" />
        <TcoWebdavSyncOperations v-else />
      </template>
    </div>

    <template
      v-if="
        step < 3 ||
        (resultView && conflictView) ||
        (publishText && !resultView && (!historyView || historyNotice))
      "
      #footerStart
    >
      <span v-if="step < 3">{{ footerHint }}</span>
      <span v-else-if="resultView && conflictView">
        采用 {{ selectedConflictCount }} 条快照记录，保留 {{ retainedConflictCount }} 条本机记录
      </span>
      <div v-else class="sync-operation-result" role="status">
        <p class="sync-result">
          <v-icon
            :data-tone="publishedId ? (publishWarning ? 'warning' : 'success') : 'error'"
            :icon="
              publishedId
                ? publishWarning
                  ? 'mdi-cloud-alert-outline'
                  : 'mdi-check-circle-outline'
                : 'mdi-alert-circle-outline'
            "
            aria-hidden="true"
            size="20"
          />
          {{ historyNotice || publishText }}
        </p>
        <div v-if="publishedId" class="sync-snapshot">
          <span>快照 ID</span>
          <code>{{ publishedId }}</code>
          <v-btn
            aria-label="复制快照 ID"
            title="复制快照 ID"
            icon="mdi-content-copy"
            size="28"
            type="button"
            variant="text"
            @click="copySnapshotId(publishedId)"
          />
        </div>
      </div>
    </template>

    <template #footer>
      <v-btn
        v-if="step === 1"
        :disabled="!canTestConnection"
        class="sync-test-button"
        type="button"
        variant="outlined"
        @click="testConnection"
      >
        <template #prepend>
          <v-progress-circular
            v-if="busyOperation === 'test'"
            aria-hidden="true"
            indeterminate
            size="18"
            tag="span"
            width="2"
          />
          <v-icon
            v-else
            :data-tone="connectionTestState"
            :icon="connectionTestIcon"
            aria-hidden="true"
            size="20"
          />
        </template>
        <span role="status">{{ connectionTestLabel }}</span>
      </v-btn>
      <v-btn v-if="step === 2" :disabled="busy" type="button" variant="text" @click="goBackStep">
        上一步
      </v-btn>
      <v-btn
        v-if="step === 1"
        :disabled="!canContinue"
        :loading="busyOperation === 'save' || busyOperation === 'continue'"
        type="button"
        variant="flat"
        @click="goToDirectoryStep"
      >
        下一步
      </v-btn>
      <v-btn
        v-else-if="step === 2"
        :disabled="!canUseConnection"
        :loading="busyOperation === 'scan' || busyOperation === 'save'"
        type="button"
        variant="flat"
        @click="confirmDirectory"
      >
        确认目录并检查
      </v-btn>
      <template v-else>
        <v-btn
          v-if="publishText && !resultView && !historyView && confirmationPending"
          :disabled="busy || waitingForSavedPassword"
          :loading="busyOperation === 'check'"
          type="button"
          variant="outlined"
          @click="checkPublish"
        >
          核对是否为最新
        </v-btn>
        <v-btn
          v-if="pullStats && !resultView && !historyView"
          :disabled="busy"
          type="button"
          variant="text"
          @click="showResultView"
        >
          查看拉取结果
        </v-btn>
        <v-btn :disabled="navigationLocked" type="button" variant="text" @click="visible = false">
          关闭
        </v-btn>
        <v-btn
          v-if="resultView && conflictView"
          :disabled="busy || waitingForSavedPassword || selectedConflictCount === 0"
          :loading="busyOperation === 'adopt'"
          type="button"
          variant="flat"
          @click="adoptConflicts"
        >
          采用 {{ selectedConflictCount }} 条快照记录
        </v-btn>
      </template>
    </template>
  </TopOverlay>
</template>

<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import { provideWebdavSync, useWebdavSync } from "@hooks/useWebdavSync.js";
import { computed } from "vue";

import TcoWebdavHistory from "./tco-webdav-history.vue";
import TcoWebdavSyncConnection from "./tco-webdav-sync-connection.vue";
import TcoWebdavSyncDirectory from "./tco-webdav-sync-directory.vue";
import TcoWebdavSyncHeader from "./tco-webdav-sync-header.vue";
import TcoWebdavSyncOperations from "./tco-webdav-sync-operations.vue";
import TcoWebdavSyncResult from "./tco-webdav-sync-result.vue";

const visible = defineModel<boolean>({ default: false });
const sync = useWebdavSync(visible);
provideWebdavSync(sync);
const {
  titleId,
  step,
  busy,
  navigationLocked,
  historyView,
  resultView,
  historyId,
  historyPageIds,
  directoryScan,
  busyOperation,
  pullSource,
  historySummaryCache,
  loadingSummaryId,
  historyPage,
  historyPageSize,
  canUseConnection,
  pullError,
  pullStats,
  selectedConflictCount,
  retainedConflictCount,
  conflictView,
  publishText,
  publication,
  publishedId,
  confirmationPending,
  footerHint,
  connectionTestState,
  connectionTestIcon,
  connectionTestLabel,
  canTestConnection,
  canContinue,
  waitingForSavedPassword,
  testConnection,
  goBackStep,
  goToDirectoryStep,
  confirmDirectory,
  closeHistoryView,
  showResultView,
  checkPublish,
  copySnapshotId,
  adoptConflicts,
  pullHistorySnapshot,
  changeHistoryPage,
  loadHistorySummary,
  refreshRemoteDirectory,
} = sync;

// 目录可能只返回部分历史。保留可复制的 ID，不把列表缺项当成已删除。
const historyNotice = computed<string>(() => {
  const scan = directoryScan.value;
  const published = publication.value;
  if (!published?.historyOnly || !scan) return "";
  if (!scan.historyListed) return "暂时无法核对历史列表，可尝试按 ID 拉取。";
  return scan.historyIds.includes(published.snapshotId)
    ? ""
    : "历史列表中未找到这份快照，请刷新或按 ID 核对。";
});
const publishWarning = computed<boolean>(() => confirmationPending.value || !!historyNotice.value);
</script>

<style lang="scss" scoped>
.sync-content {
  display: flex;
  flex-direction: column;
  gap: 16px;

  --sync-success: color-mix(in srgb, var(--tgc-od-green) 65%, var(--app-page-content));
  --sync-warning: color-mix(in srgb, var(--tgc-od-orange) 65%, var(--app-page-content));
  --sync-error: color-mix(in srgb, var(--tgc-od-red) 75%, var(--app-page-content));
}

.sync-content--history,
.sync-content--result,
.sync-content--directory {
  overflow: hidden;
  min-height: 0;
  flex: 1;
}

.sync-content--connection,
.sync-content--operations {
  flex: 1;
}

.sync-history-body {
  min-height: 0;
  flex: 1;
}

.sync-history-heading {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 12px;

  h3 {
    margin: 0;
    color: var(--common-text-title);
    font-size: 16px;
    font-weight: 600;
    line-height: 24px;
  }
}

.sync-square-icon {
  border-radius: 4px;
  background: var(--box-bg-2);
}

.sync-test-button,
.sync-operation-result {
  --sync-success: color-mix(in srgb, var(--tgc-od-green) 65%, var(--app-page-content));
  --sync-warning: color-mix(in srgb, var(--tgc-od-orange) 65%, var(--app-page-content));
  --sync-error: color-mix(in srgb, var(--tgc-od-red) 75%, var(--app-page-content));
}

[data-tone="success"] {
  color: var(--sync-success);
}

[data-tone="warning"] {
  color: var(--sync-warning);
}

[data-tone="error"] {
  color: var(--sync-error);
}

.sync-test-button {
  min-width: 120px;
}

.sync-operation-result {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: flex-start;
  gap: 0;
}

.sync-result {
  margin: 0;
  color: var(--box-text-2);
  font-size: 14px;
  line-height: 24px;
  overflow-wrap: anywhere;

  .v-icon {
    margin-inline-end: 4px;
  }
}

.sync-snapshot {
  display: flex;
  width: 100%;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  color: var(--box-text-4);
  font-size: 12px;
  gap: 4px 8px;
  line-height: 20px;

  code {
    min-width: 0;
    color: var(--box-text-2);
    overflow-wrap: anywhere;
    user-select: text;
  }
}
</style>
