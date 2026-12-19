<!-- 剧诗概况战斗数据 -->
<template>
  <div class="tucfi-box">
    <div class="tucfi-label">
      <slot name="label">{{ props.label }}</slot>
    </div>
    <div v-if="!props.data">
      <span class="tucfi-data">暂无数据</span>
    </div>
    <div v-else-if="!Array.isArray(props.data)" class="tucfi-data">
      <TItemBox :model-value="getBox(props.data)" />
    </div>
    <div v-else class="tucfi-icons">
      <div v-for="(item, idx) in props.data" :key="idx" class="tucfi-icon">
        <TItemBox :model-value="getBox2(item)" />
      </div>
      <div v-if="props.data.length === 0" class="tucfi-data">暂无数据</div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import TItemBox, { type TItemBoxData } from "@comp/app/t-item-box.vue";
import { getWikiBrief } from "@utils/game/wikiBrief.js";

import { AppCharacterData } from "@/data/index.js";

/**
 * 剧诗战斗摘要参数，保留历史缺失状态。
 * @since Beta v0.14.2
 */
type TucFightProps = {
  label: string;
  data: TGApp.Sqlite.Combat.FightAvatar | Array<TGApp.Sqlite.Combat.FightAvatar> | null | undefined;
};

const props = defineProps<TucFightProps>();

function getBackground(item: TGApp.Sqlite.Combat.FightAvatar): string {
  const rarity =
    item.rarity ?? AppCharacterData.find((character) => character.id === item.avatar_id)?.star;
  return `/icon/bg/${rarity ?? 0}-BGC.webp`;
}

function getBox(role: TGApp.Sqlite.Combat.FightAvatar): TItemBoxData {
  return {
    bg: getBackground(role),
    clickable: false,
    display: "inner",
    height: "60px",
    icon: `/WIKI/character/${role.avatar_id}.webp`,
    innerText: String(role.value),
    innerHeight: 20,
    innerBlur: "5px",
    lt: "",
    ltSize: "0",
    size: "60px",
  };
}

function getBox2(item: TGApp.Sqlite.Combat.FightAvatar): TItemBoxData {
  let findI = getWikiBrief(item.avatar_id);
  return {
    bg: getBackground(item),
    clickable: false,
    display: "inner",
    height: "60px",
    icon: `/WIKI/character/${item.avatar_id}.webp`,
    innerText: findI ? findI.name : "",
    innerHeight: findI ? 20 : 0,
    innerBlur: "5px",
    lt: "",
    ltSize: "0",
    size: "60px",
  };
}
</script>
<style lang="scss" scoped>
.tucfi-box {
  display: flex;
  width: 100%;
  height: auto;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-2);
  font-family: var(--font-title);
  font-weight: normal;
  gap: 8px;
}

.tucfi-label {
  color: var(--box-text-4);
  font-size: 18px;
  white-space: nowrap;
}

.tucfi-data {
  color: var(--box-text-8);
  font-size: 18px;
  white-space: nowrap;
}

.tucfi-icons {
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 8px;
}
</style>
