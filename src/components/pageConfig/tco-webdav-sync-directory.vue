<template>
  <div class="sync-directory-step">
    <div class="sync-fields">
      <label :for="directoryInputId">同步目录</label>
      <div class="sync-directory-input">
        <v-text-field
          :id="directoryInputId"
          v-model="directory"
          :disabled="busy"
          :error-messages="directoryError ? [directoryError] : []"
          autocomplete="off"
          density="compact"
          hide-details="auto"
          placeholder="相对 WebDAV 地址，留空使用地址根目录"
          variant="outlined"
        />
        <v-btn
          :disabled="busy"
          :loading="busyOperation === 'browse'"
          aria-label="浏览填写的目录"
          title="浏览填写的目录"
          icon="mdi-folder-search-outline"
          size="40"
          type="button"
          variant="text"
          @click="browseDirectory(directory)"
        />
      </div>
    </div>
    <TcoWebdavDirectory
      class="sync-directory-browser"
      :busy
      :loading="busyOperation === 'browse'"
      :path="browsePath"
      :directories="directoryListing?.directories ?? null"
      :error="browseError"
      @browse="browseDirectory"
    />
  </div>
</template>

<script lang="ts" setup>
import { useWebdavSyncContext } from "@hooks/useWebdavSync.js";

import TcoWebdavDirectory from "./tco-webdav-directory.vue";

const {
  directoryInputId,
  directory,
  busy,
  directoryError,
  busyOperation,
  browsePath,
  directoryListing,
  browseError,
  browseDirectory,
} = useWebdavSyncContext();
</script>

<style lang="scss" scoped>
.sync-directory-step {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  gap: 16px;
}

.sync-fields {
  display: grid;
  align-items: start;
  gap: 8px 12px;
  grid-template-columns: max-content minmax(0, 1fr);

  label {
    color: var(--box-text-2);
    font-size: 14px;
    line-height: 20px;
    padding-block-start: 10px;
  }
}

.sync-directory-step > .sync-fields {
  flex-shrink: 0;
}

.sync-directory-input {
  display: flex;
  min-width: 0;
  align-items: start;
  gap: 8px;

  :deep(.v-input) {
    min-width: 0;
    flex: 1;
  }
}

.sync-directory-browser {
  min-height: 0;
  flex: 1;
}

@media (width <= 480px) {
  .sync-fields {
    gap: 4px;
    grid-template-columns: minmax(0, 1fr);

    label {
      padding-block-start: 0;
    }
  }
}
</style>
