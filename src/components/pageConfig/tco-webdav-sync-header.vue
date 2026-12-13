<template>
  <div class="sync-header">
    <div class="sync-heading">
      <h2 :id="titleId">跨设备同步</h2>
    </div>
    <ol aria-label="同步步骤" class="sync-stepper">
      <li
        v-for="item in stepItems"
        :key="item.id"
        :aria-current="step === item.id ? 'step' : undefined"
        :class="{
          'sync-step--active': step === item.id,
          'sync-step--complete': step > item.id,
        }"
        class="sync-step"
      >
        <span aria-hidden="true" class="sync-step-number">{{ item.id }}</span>
        <span class="sync-step-title">{{ item.title }}</span>
      </li>
    </ol>
    <p class="sync-description">同步祈愿与高难记录，不含登录信息。</p>
  </div>
</template>

<script lang="ts" setup>
import { useWebdavSyncContext } from "@hooks/useWebdavSync.js";

const { titleId, stepItems, step } = useWebdavSyncContext();
</script>

<style lang="scss" scoped>
.sync-header {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-wrap: wrap;
  align-items: center;
  gap: 0 16px;
}

.sync-heading {
  display: flex;
  min-width: 0;
  flex: 1 1 auto;

  h2 {
    margin: 0;
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: normal;
    line-height: 26px;
  }
}

.sync-stepper {
  display: flex;
  min-width: 0;
  flex: 0 0 244px;
  padding: 0;
  margin: 0;
  list-style: none;
}

.sync-step {
  display: flex;
  min-width: 0;
  flex: 1 1 0;
  align-items: center;
  color: var(--box-text-4);
  font-size: 12px;
  gap: 8px;
  line-height: 16px;
}

.sync-step:not(:last-child)::after {
  min-width: 8px;
  flex: 1 1 16px;
  border-block-start: 1px solid var(--common-shadow-2);
  content: "";
}

.sync-step--complete:not(:last-child)::after {
  border-block-start-color: var(--tgc-od-orange);
}

.sync-step-number {
  display: inline-flex;
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: var(--box-bg-2);
  color: var(--box-text-2);
  font-size: 12px;
  line-height: 24px;
}

.sync-step-title {
  min-width: 0;
  color: inherit;
  white-space: nowrap;
}

.sync-step--active,
.sync-step--complete {
  color: var(--common-text-title);
}

.sync-step--active .sync-step-number,
.sync-step--complete .sync-step-number {
  background: var(--tgc-od-orange);
  color: var(--app-page-bg);
}

.sync-description {
  flex-basis: 100%;
  margin: 0;
  color: var(--box-text-2);
  font-size: 12px;
  line-height: 16px;
}

@media (width <= 480px) {
  .sync-header {
    gap: 0 8px;
  }

  .sync-stepper {
    flex-basis: 100%;
  }
}
</style>
