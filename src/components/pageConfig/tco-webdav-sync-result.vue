<template>
  <div class="sync-result-view">
    <div class="sync-history-heading sync-conflict-heading">
      <v-btn
        :disabled="busy"
        :aria-label="conflictView ? '返回拉取结果' : '返回同步'"
        :title="conflictView ? '返回拉取结果' : '返回同步'"
        class="sync-square-icon"
        icon="mdi-arrow-left"
        size="32"
        type="button"
        variant="tonal"
        @click="returnFromResult"
      />
      <h3 role="status">
        {{ conflictView ? "冲突处理" : hasAdoptedRecords ? "已采用所选记录" : "拉取完成" }}
      </h3>
      <v-btn
        v-if="!conflictView && (conflictSelection.groups.length > 0 || omittedConflicts > 0)"
        :disabled="busy"
        class="sync-conflict-open"
        prependIcon="mdi-format-list-checks"
        type="button"
        variant="flat"
        @click="openConflictView"
      >
        处理冲突
      </v-btn>
    </div>
    <div v-if="!conflictView" class="sync-pull-view">
      <section v-if="pullStats" class="sync-pull-result">
        <table class="sync-counts">
          <thead>
            <tr>
              <th scope="col">记录</th>
              <th scope="col">新增</th>
              <th scope="col">相同</th>
              <th scope="col">保留本机</th>
              <th v-if="hasAdoptedRecords" scope="col">已采用</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in conflictSelection.rows" :key="row.label">
              <th scope="row">{{ row.label }}</th>
              <td>{{ row.inserted }}</td>
              <td>{{ row.identical }}</td>
              <td>{{ row.conflicts }}</td>
              <td v-if="hasAdoptedRecords">{{ row.adopted }}</td>
            </tr>
          </tbody>
        </table>
      </section>
    </div>
    <TcoWebdavConflicts
      v-else
      v-model:adoptedTypes="selectedAdoptionTypes"
      v-model:decisions="conflictDecisions"
      :records="conflictSelection.records"
      :groups="conflictSelection.groups"
      :omitted="omittedConflicts"
      :busy
    />
  </div>
</template>

<script lang="ts" setup>
import { useWebdavSyncContext } from "@hooks/useWebdavSync.js";

import TcoWebdavConflicts from "./tco-webdav-conflicts.vue";

const {
  busy,
  conflictView,
  returnFromResult,
  hasAdoptedRecords,
  conflictSelection,
  omittedConflicts,
  openConflictView,
  pullStats,
  selectedAdoptionTypes,
  conflictDecisions,
} = useWebdavSyncContext();
</script>

<style lang="scss" scoped>
@use "@styles/utils.scss" as utils;

.sync-result-view {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  gap: 16px;
}

.sync-pull-view {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  gap: 16px;
  overflow-y: auto;
}

.sync-pull-result {
  display: flex;
  min-width: 0;
  flex-direction: column;
  align-items: flex-start;
  gap: 8px;
}

.sync-counts {
  width: 100%;
  border-collapse: collapse;
  color: var(--box-text-2);
  font-size: 12px;
  line-height: 20px;

  th,
  td {
    padding: 8px;
    border-bottom: 1px solid var(--common-shadow-1);
    font-variant-numeric: tabular-nums;
    text-align: end;
  }

  th:first-child {
    text-align: start;
  }

  thead th {
    color: var(--box-text-4);
    font-weight: normal;
  }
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

.sync-conflict-heading {
  flex-wrap: wrap;
  gap: 8px;

  .sync-conflict-open {
    margin-inline-start: auto;
  }

  :deep(.sync-conflict-open.v-btn--variant-flat) {
    @include utils.overlay-primary-button;

    &:enabled {
      color: var(--tgc-od-red);
    }
  }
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
</style>
