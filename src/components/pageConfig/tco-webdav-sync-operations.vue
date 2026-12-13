<template>
  <div class="sync-operations">
    <div class="sync-target">
      <v-icon aria-hidden="true" icon="mdi-folder-sync-outline" size="24" />
      <div class="sync-target-path">
        <strong :title="directory.trim()">{{ directory.trim() || "根目录" }}</strong>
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
        <div class="sync-transfer-heading">
          <v-icon aria-hidden="true" icon="mdi-cloud-download-outline" size="28" />
          <h3>拉取远程记录</h3>
        </div>
        <p v-if="directoryScan?.canPull">补入本机缺失的记录，冲突保留本机版本。</p>
        <p v-else-if="compatibilityMode" class="sync-unavailable">
          选择历史快照或输入快照 ID，补入本机缺失的记录。
        </p>
        <p v-else class="sync-unavailable">没有可拉取的当前快照</p>
        <div class="sync-transfer-actions">
          <v-btn
            v-if="!compatibilityMode"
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
            {{ compatibilityMode ? "从历史快照拉取" : "自定义拉取" }}
          </v-btn>
        </div>
      </section>
      <section class="sync-transfer">
        <div class="sync-transfer-heading">
          <v-icon aria-hidden="true" icon="mdi-cloud-upload-outline" size="28" />
          <h3>上传本机记录</h3>
        </div>
        <p v-if="directoryScan?.publishExpectation">
          {{
            compatibilityMode ? "每次上传都保留已有快照。" : "将本机祈愿与高难记录保存为远程快照。"
          }}
        </p>
        <p v-else class="sync-unavailable">当前目录暂不能安全上传</p>
        <v-btn
          :disabled="!canPublishRecords"
          :loading="busyOperation === 'publish'"
          type="button"
          variant="flat"
          @click="sync('publish')"
        >
          {{ compatibilityMode ? "追加历史快照" : "上传记录" }}
        </v-btn>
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
  compatibilityMode,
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
  gap: 12px;
}

.sync-target {
  display: flex;
  min-width: 0;
  align-items: center;
  padding: 8px 12px;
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

  strong,
  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  strong {
    font-size: 14px;
    font-weight: 600;
    line-height: 20px;
  }

  span {
    color: var(--box-text-4);
    font-size: 12px;
    line-height: 16px;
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
  display: flex;
  flex: 1;
  gap: 12px;
}

.sync-transfer {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  padding: 12px 16px;
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
  gap: 8px;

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
    font-size: 12px;
    line-height: 20px;
    padding-inline-start: 40px;
  }

  > .v-btn {
    margin-block-start: auto;
  }

  :deep(.v-btn--variant-flat) {
    @include utils.overlay-primary-button;
  }
}

.sync-transfer-heading {
  display: flex;
  align-items: center;
  color: var(--box-text-4);
  gap: 12px;
}

.sync-transfer-actions {
  display: flex;
  gap: 8px;
  margin-block-start: auto;

  > .v-btn {
    flex: 1;
  }
}

.sync-unavailable {
  color: var(--box-text-4);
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
    flex-direction: column;
  }
}
</style>
