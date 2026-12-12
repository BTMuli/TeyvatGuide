<template>
  <div class="sync-operations">
    <div class="sync-target">
      <v-icon aria-hidden="true" icon="mdi-folder-sync-outline" size="24" />
      <div class="sync-target-path">
        <strong>{{ directory.trim() || "根目录" }}</strong>
        <span :title="confirmedAddress">{{ confirmedAddress }}</span>
      </div>
      <v-btn
        :disabled="busy"
        aria-label="更换同步目录"
        title="更换目录"
        class="sync-square-icon"
        icon="mdi-folder-edit-outline"
        size="32"
        type="button"
        variant="tonal"
        @click="goBackStep"
      />
    </div>
    <div v-if="directoryScan" :data-tone="scanTone" class="sync-scan-result" role="status">
      <v-icon :icon="scanIcon" aria-hidden="true" size="24" />
      <div>
        <h3>{{ scanTitle }}</h3>
        <p v-if="!directoryScan.publishExpectation || directoryScan.kind !== 'ready'">
          {{ directoryScan.message }}
        </p>
      </div>
      <v-btn
        :disabled="busy || !canUseConnection"
        :loading="busyOperation === 'scan'"
        aria-label="刷新远程记录状态"
        title="刷新远程记录状态"
        class="sync-scan-refresh"
        icon="mdi-refresh"
        size="32"
        type="button"
        variant="text"
        @click="refreshRemoteDirectory"
      />
    </div>

    <div class="sync-transfers">
      <section class="sync-transfer">
        <v-icon aria-hidden="true" icon="mdi-cloud-download-outline" size="28" />
        <h3>拉取远程记录</h3>
        <p>补入本机缺失的记录，冲突保留本机版本。</p>
        <div class="sync-transfer-actions">
          <v-btn
            :disabled="!canPullLatestRecords"
            :loading="busyOperation === 'pull' && pullSource === 'latest'"
            type="button"
            variant="outlined"
            @click="sync('pull')"
          >
            拉取最新记录
          </v-btn>
          <v-btn
            :disabled="!canUseConnection"
            type="button"
            variant="tonal"
            @click="openHistoryView"
          >
            自定义拉取
          </v-btn>
        </div>
        <span v-if="!directoryScan?.canPull" class="sync-unavailable">没有可拉取的当前快照</span>
      </section>
      <section class="sync-transfer">
        <v-icon aria-hidden="true" icon="mdi-cloud-upload-outline" size="28" />
        <h3>上传本机记录</h3>
        <p>将本机祈愿与高难记录保存为远程快照。</p>
        <v-btn
          :disabled="!canPublishRecords"
          :loading="busyOperation === 'publish'"
          type="button"
          variant="flat"
          @click="sync('publish')"
        >
          上传记录
        </v-btn>
        <span v-if="!directoryScan?.publishExpectation" class="sync-unavailable">
          当前目录暂不能安全上传
        </span>
      </section>
    </div>

    <p v-if="pullError" class="sync-result" role="status">
      <v-icon aria-hidden="true" data-tone="error" icon="mdi-alert-circle-outline" size="20" />
      {{ pullError }}
    </p>
  </div>
</template>

<script lang="ts" setup>
import { useWebdavSyncContext } from "@hooks/useWebdavSync.js";

const {
  directory,
  confirmedAddress,
  busy,
  sync,
  goBackStep,
  directoryScan,
  scanTone,
  scanIcon,
  scanTitle,
  canUseConnection,
  busyOperation,
  refreshRemoteDirectory,
  canPullLatestRecords,
  pullSource,
  openHistoryView,
  canPublishRecords,
  pullError,
} = useWebdavSyncContext();
</script>

<style lang="scss" scoped>
@use "@styles/utils.scss" as utils;

.sync-operations {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  gap: 16px;
}

.sync-target {
  display: flex;
  min-width: 0;
  align-items: center;
  padding: 12px;
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
  gap: 12px;
}

.sync-target-path {
  display: flex;
  overflow: hidden;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 4px;

  strong {
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
    overflow-wrap: anywhere;
  }

  span {
    overflow: hidden;
    color: var(--box-text-4);
    font-size: 12px;
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

.sync-square-icon {
  border-radius: 4px;
  background: var(--box-bg-2);
}

.sync-scan-refresh {
  flex-shrink: 0;
  margin-inline-start: auto;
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

.sync-scan-result {
  display: flex;
  align-items: flex-start;
  gap: 12px;

  > div {
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 4px;
  }

  h3,
  p {
    margin: 0;
  }

  h3 {
    color: var(--common-text-title);
    font-size: 16px;
    font-weight: 600;
    line-height: 24px;
  }

  p {
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 20px;
    overflow-wrap: anywhere;
  }
}

.sync-transfers {
  display: grid;
  flex: 1;
  gap: 12px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.sync-transfer {
  display: grid;
  min-width: 0;
  align-content: start;
  align-items: start;
  padding: 16px;
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
  gap: 8px 12px;
  grid-template-columns: 28px minmax(0, 1fr);
  grid-template-rows: auto minmax(40px, 1fr) auto;

  > .v-icon {
    color: var(--box-text-4);
    grid-row: 1 / 3;
  }

  h3,
  p {
    margin: 0;
  }

  h3 {
    color: var(--common-text-title);
    font-size: 16px;
    font-weight: 600;
    line-height: 24px;
  }

  p {
    min-height: 40px;
    font-size: 12px;
    grid-column: 2;
    line-height: 20px;
  }

  > .v-btn,
  > span {
    grid-column: 1 / -1;
  }

  :deep(.v-btn--variant-flat) {
    @include utils.overlay-primary-button;
  }
}

.sync-transfer-actions {
  display: grid;
  gap: 8px;
  grid-column: 1 / -1;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.sync-unavailable {
  margin: 0;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 20px;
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

@media (width <= 600px) {
  .sync-transfers {
    grid-template-columns: minmax(0, 1fr);
  }

  .sync-transfer p {
    min-height: 0;
  }
}
</style>
