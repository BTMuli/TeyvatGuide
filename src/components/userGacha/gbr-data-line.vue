<!-- 颂愿数据项展示行 -->
<template>
  <div class="gbr-dl-box">
    <div class="gbr-dl-progress" />
    <div class="gbr-dl-icon">
      <img :src="`/icon/bg/${props.data.rank}-BGC.webp`" alt="bg" class="bg" />
      <img :alt="props.data.name" :src="getIcon()" class="icon" />
    </div>
    <div class="gbr-dl-base">
      <div class="gbr-dl-name">{{ props.data.name }}</div>
      <div class="gbr-dl-time">{{ props.data.time }}</div>
    </div>
    <div class="gbr-dl-info">
      <div class="gbr-dl-cnt">{{ props.count }}</div>
      <div v-if="hint !== ''" class="gbr-dl-hint">{{ hint }}</div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import { computed } from "vue";

import { AppGachaBData } from "@/data/index.js";

export type GbrDataLineProps = { data: TGApp.Sqlite.Gacha.GachaB; count: number };

const props = defineProps<GbrDataLineProps>();
const hint = getEndHint();

function getIcon(): string {
  const find = AppGachaBData.find((i) => i.id.toString() === props.data.itemId);
  if (!find) return `/UI/nav/paimon.webp`;
  return `/WIKI/gachaB/${find.icon}.webp`;
}

function getEndHint(): string {
  if (props.data.gachaType === "1000") return "";
  if (!props.data.isUp) return "歪";
  return "";
}

const progressColor = computed<string>(() => {
  if (hint === "UP" && props.data.rank === "5") return "#d19a66";
  if (hint === "UP" && props.data.rank === "4") return "#c678dd";
  if (hint === "歪") return "#e06c75";
  return "#61afef";
});
const progressWidth = computed<string>(() => {
  if (props.data.rank === "5") {
    if (props.data.gachaType === "2000") return ((props.count / 80) * 100).toFixed(2) + "%";
    return ((props.count / 90) * 100).toFixed(2) + "%";
  }
  if (props.data.rank === "4") return ((props.count / 10) * 100).toFixed(2) + "%";
  return "0%";
});
</script>
<style lang="scss" scoped>
.gbr-dl-box {
  position: relative;
  display: flex;
  width: 100%;
  height: 48px;
  box-sizing: border-box;
  align-items: center;
  justify-content: flex-start;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-2);
  column-gap: 4px;
}

.gbr-dl-progress {
  position: absolute;
  bottom: 0;
  left: 0;
  width: v-bind(progressWidth); /* stylelint-disable-line value-keyword-case */
  max-width: 100%;
  height: 4px;
  border-radius: 4px;
  background: v-bind(progressColor); /* stylelint-disable-line value-keyword-case */
}

.gbr-dl-icon {
  position: relative;
  display: flex;
  overflow: hidden;
  width: 32px;
  height: 32px;
  box-sizing: border-box;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 2px;
  border-radius: 4px;

  .bg {
    position: absolute;
    z-index: 0;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
  }

  .icon {
    position: relative;
    z-index: 1;
    width: 100%;
    height: 100%;
  }
}

.gbr-dl-base {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
}

.gbr-dl-name {
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 14px;
  font-weight: normal;
  line-height: 18px;
}

.gbr-dl-time {
  color: var(--box-text-7);
  font-size: 12px;
  line-height: 14px;
}

.gbr-dl-info {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-left: auto;
  column-gap: 4px;
}

.gbr-dl-cnt {
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-weight: normal;
}

.gbr-dl-hint {
  display: flex;
  width: 32px;
  height: 32px;
  align-items: center;
  justify-content: center;
  padding: 4px;
  border-radius: 50%;
  background: var(--box-bg-3);
  color: v-bind(progressColor); /* stylelint-disable-line value-keyword-case */
  font-family: var(--font-title);
  font-weight: normal;
  transform: rotate(25deg);
}
</style>
