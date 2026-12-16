<!-- 尘歌壶数据汇总 -->
<template>
  <div class="tur-ho-container">
    <div class="tur-hoc-overview">
      <template v-if="overview">
        <div class="tur-hoco-item">
          <img :src="overview.comfort_level_icon" alt="icon" class="tur-hoco-value-icon" />
          <span class="tur-hoco-value">{{ overview.comfort_level_name }}</span>
        </div>
        <div class="tur-hoco-item">
          <span class="tur-hoco-value">{{ props.homes.length }}</span>
          <span class="tur-hoco-description">解锁洞天</span>
        </div>
        <div class="tur-hoco-item">
          <span class="tur-hoco-value">{{ overview.level }}</span>
          <span class="tur-hoco-description">信任等阶</span>
        </div>
        <div class="tur-hoco-item">
          <span class="tur-hoco-value">{{ overview.comfort_num }}</span>
          <span class="tur-hoco-description">最高洞天仙力</span>
        </div>
        <div class="tur-hoco-item">
          <span class="tur-hoco-value">{{ overview.item_num }}</span>
          <span class="tur-hoco-description">获得摆设数</span>
        </div>
        <div class="tur-hoco-item">
          <span class="tur-hoco-value">{{ overview.visit_num }}</span>
          <span class="tur-hoco-description">历史访客数</span>
        </div>
      </template>
      <div v-else class="tur-hoco-item">
        <span class="tur-hoco-value">0</span>
        <span class="tur-hoco-description">暂未解锁洞天</span>
      </div>
    </div>
    <div v-for="row in homeRows" :key="row[0].name" class="tur-hoc-row">
      <TurHomeItem v-for="item in row" :key="item.name" :icon="item.icon" :name="item.name" />
    </div>
  </div>
</template>
<script lang="ts" setup>
import { computed } from "vue";

import TurHomeItem from "./tur-home-item.vue";

type TurHomeOverviewProps = { homes: Array<TGApp.Game.Record.Home> };

const props = defineProps<TurHomeOverviewProps>();
const overview = computed<TGApp.Game.Record.Home | undefined>(() => props.homes[0]);
const columns = computed<number>(() =>
  props.homes.length === 7 || props.homes.length === 8 ? 4 : 3,
);
const homeRows = computed<Array<Array<TGApp.Game.Record.Home>>>(() => {
  const rows: Array<Array<TGApp.Game.Record.Home>> = [];
  // 从末行开始分组，让不足一行的洞天在首行居中。
  for (let end = props.homes.length; end > 0; end -= columns.value) {
    rows.unshift(props.homes.slice(Math.max(0, end - columns.value), end));
  }
  return rows;
});
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.tur-ho-container {
  position: relative;
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  row-gap: 8px;
}

.tur-hoc-overview {
  position: relative;
  display: flex;
  width: fit-content;
  max-width: 100%;
  box-sizing: border-box;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  padding: 8px;
  border-radius: 4px;
  -webkit-backdrop-filter: blur(4px);
  backdrop-filter: blur(4px);
  background: var(--common-shadow-1);
  column-gap: 16px;
  white-space: nowrap;
}

.tur-hoco-item {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  row-gap: 4px;

  img {
    width: 24px;
    height: 24px;
  }

  .tur-hoco-value {
    color: var(--tgc-od-orange);
    font-family: var(--font-title);
    font-size: 16px;
    font-weight: normal;
  }

  .tur-hoco-description {
    color: var(--box-text-4);
    font-family: var(--font-text);
    font-size: 16px;
  }
}

.tur-hoc-row {
  --gap: 8px;

  display: flex;
  width: 100%;
  justify-content: center;
  gap: var(--gap);
  white-space: nowrap;

  > * {
    flex: 0 0 calc((100% + var(--gap)) / v-bind(columns) - var(--gap));
  }
}
</style>
