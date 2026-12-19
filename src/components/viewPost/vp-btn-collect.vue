<template>
  <div class="tbc-box" :class="isActive ? 'active' : ''" data-html2canvas-ignore>
    <button
      :aria-label="collectTitle"
      :aria-pressed="isActive"
      :title="collectTitle"
      class="tbc-btn"
      type="button"
      @click="switchCollect()"
    >
      <v-icon size="20">
        {{ isActive ? "mdi-star" : "mdi-star-outline" }}
      </v-icon>
    </button>
    <div v-if="isMiyoushe" class="tbc-edit tbc-miyoushe" title="米游社收藏">
      <img alt="米游社收藏" src="/platforms/mhy/mys.webp" />
    </div>
    <button
      v-else-if="isCollected"
      aria-label="编辑收藏"
      class="tbc-edit"
      title="编辑收藏"
      type="button"
      @click="showEdit = !showEdit"
    >
      <v-icon size="8">mdi-pencil</v-icon>
    </button>
  </div>
  <VpOverlayCollect v-model="showEdit" :post="props.data" @submit="refresh()" />
</template>
<script lang="ts" setup>
import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import TSUserCollection from "@Sqlm/userCollect.js";
import { event } from "@tauri-apps/api";
import TGLogger from "@utils/system/TGLogger.js";
import { computed, onBeforeMount, ref, shallowRef, watch } from "vue";

import VpOverlayCollect from "./vp-overlay-collect.vue";

/**
 * 帖子收藏按钮参数
 * @since Beta v0.13.1
 */
type TbCollectProps = {
  modelValue: number;
  data?: TGApp.BBS.Post.FullData;
  miyoushe?: boolean;
  miyousheCollected?: boolean;
  miyousheLoading?: boolean;
};

const props = defineProps<TbCollectProps>();
const emit = defineEmits<{ miyousheToggle: [] }>();
const isCollected = ref<boolean>(false);
const showEdit = ref<boolean>(false);
const collect = shallowRef<Array<TGApp.Sqlite.Collection.PcMap>>([]);
const isMiyoushe = computed<boolean>(() => props.miyoushe === true);
const isActive = computed<boolean>(() =>
  isMiyoushe.value ? props.miyousheCollected === true : isCollected.value,
);
const collectTitle = computed<string>(() => {
  if (isMiyoushe.value) return isActive.value ? "取消米游社收藏" : "米游社收藏";
  return isActive.value ? "取消收藏" : "收藏";
});

onBeforeMount(async () => {
  if (!isMiyoushe.value) await refresh();
});

async function refresh(): Promise<void> {
  await event.emit("refreshCollect");
  const check = await TSUserCollection.getPostCollect(props.modelValue.toString());
  if (typeof check === "boolean") {
    isCollected.value = check;
    collect.value = [];
    return;
  }
  isCollected.value = true;
  collect.value = check;
}

watch(
  () => props.data,
  async (val) => {
    if (isMiyoushe.value) return;
    if (!val) return;
    if (!isCollected.value) return;
    const res = await TSUserCollection.updatePostInfo(props.modelValue.toString(), val);
    await event.emit("refreshCollect");
    if (!res) {
      showSnackbar.warn("更新帖子信息失败，数据库中不存在帖子信息！");
      return;
    }
    showSnackbar.success("已更新帖子信息");
    await TGLogger.Info(`[TbCollect] 更新帖子信息：${props.modelValue.toString()}`);
  },
);

watch(
  () => props.miyoushe,
  async (enabled) => {
    if (enabled) {
      showEdit.value = false;
      return;
    }
    await refresh();
  },
);

async function switchCollect(): Promise<void> {
  if (isMiyoushe.value) {
    if (props.miyousheLoading) return;
    emit("miyousheToggle");
    return;
  }
  if (!isCollected.value) {
    if (!props.data) {
      showSnackbar.warn("未获取到帖子信息");
      return;
    }
    await TSUserCollection.addCollect(props.modelValue.toString(), props.data);
    await event.emit("refreshCollect");
    isCollected.value = true;
    showSnackbar.success("收藏成功");
    return;
  }
  if (collect.value.length > 1) {
    const check = await showDialog.check("确定取消收藏？", "该帖子有多个收藏分类，是否全部取消？");
    if (!check) return;
  }
  await TSUserCollection.deletePostCollect(props.modelValue.toString(), true);
  await event.emit("refreshCollect");
  isCollected.value = false;
  showSnackbar.success("取消收藏成功");
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

@media (prefers-reduced-motion: reduce) {
  .tbc-box {
    transition: none;

    &:hover,
    &:active {
      transform: none;
    }
  }
}

.tbc-box {
  @include github-styles.github-card;

  position: fixed;
  z-index: 1;
  top: 64px;
  right: 16px;
  display: flex;
  width: 36px;
  height: 36px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  transition:
    transform var(--motion-duration-fast) var(--motion-ease-standard),
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    box-shadow var(--motion-duration-fast) var(--motion-ease-standard);

  &.active {
    background: var(--tgc-btn-1);
    box-shadow: 1px 3px 6px var(--common-shadow-2);
    color: var(--btn-text);
  }

  &:hover {
    box-shadow: 2px 4px 12px var(--common-shadow-4);
    transform: scale(1.06);
  }

  &:active {
    transform: scale(0.96);
  }

  &:hover:not(.active) {
    background: var(--common-shadow-1);
  }
}

/* stylelint-disable no-descending-specificity */

.dark .tbc-box {
  border: 1px solid var(--common-shadow-1);
  box-shadow: 1px 3px 6px var(--common-shadow-t-2);

  &:not(.active) {
    @include github-styles.github-card("dark");

    &:hover {
      background: var(--box-bg-4);
    }
  }
}

/* stylelint-enable no-descending-specificity */

.tbc-btn {
  position: relative;
  z-index: 1;
  display: flex;
  width: 100%;
  height: 100%;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: inherit;
  cursor: pointer;

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.tbc-edit {
  @include github-styles.github-card;

  position: absolute;
  z-index: 2;
  right: -4px;
  bottom: -4px;
  display: flex;
  width: 16px;
  height: 16px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: unset;
  border-radius: 50%;
  color: inherit;
  cursor: pointer;

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.tbc-miyoushe {
  padding: 3px;
  cursor: default;

  img {
    display: block;
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
}

.dark .tbc-edit {
  @include github-styles.github-card("dark");
}
</style>
