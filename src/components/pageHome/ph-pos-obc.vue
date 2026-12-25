<!-- 观测枢活动组件组件  -->
<template>
  <div class="ph-po-card">
    <div class="ph-po-top">
      <div class="ph-po-main">
        <button
          :aria-label="`查看 ${props.pos.title}`"
          class="ph-po-left"
          type="button"
          @click="openPosition()"
        >
          <TMiImg :ori="true" :src="props.pos.icon" alt="icon" />
        </button>
        <div class="ph-po-right">
          <div :title="props.pos.title" class="ph-po-title">{{ props.pos.title }}</div>
          <div class="ph-po-sub">{{ props.pos.abstract }}</div>
        </div>
      </div>
      <v-btn class="ph-po-btn" variant="elevated" @click="openPosition()">查看</v-btn>
    </div>
    <div class="ph-po-bottom">
      <div class="ph-po-period">
        <v-icon>mdi-calendar-clock</v-icon>
        <span class="time">
          {{ props.pos.create_time }}
          ~
          {{ endTs === 0 ? "未知" : fmtUtil.dateTime(endTs) }}
        </span>
      </div>
      <div class="ph-po-rest">
        <v-icon>mdi-clock-outline</v-icon>
        <span v-if="!hasEndTime">未知</span>
        <span v-else-if="restTs === 0">已结束</span>
        <span v-else-if="restTs < durationTs">剩余时间：{{ fmtUtil.remainingTime(restTs) }}</span>
        <span v-else>未开始</span>
      </div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import TMiImg from "@comp/app/t-mi-img.vue";
import showSnackbar from "@comp/func/snackbar.js";
import { openUrl } from "@tauri-apps/plugin-opener";
import { parseLink } from "@utils/app/linkParser.js";
import { createPost, toObcPage } from "@utils/app/TGWindow.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { computed, onMounted, onUnmounted, ref } from "vue";

type PhPosObcProps = { pos: TGApp.BBS.Obc.PositionItem };

// eslint-disable-next-line no-undef
let timer: NodeJS.Timeout | null = null;
const props = defineProps<PhPosObcProps>();
const endTs = ref<number>(0);
const restTs = ref<number>(0);
const durationTs = ref<number>(0);
const hasEndTime = computed<boolean>(() => endTs.value !== 0);

onMounted(() => {
  endTs.value = Number(props.pos.end_time);
  restTs.value = endTs.value === 0 ? 0 : endTs.value - Date.now();
  if (restTs.value > 0) {
    durationTs.value = endTs.value - new Date(props.pos.create_time).getTime();
  }
  if (timer !== null) clearInterval(timer);
  timer = setInterval(handlePosition, 1000);
});

function handlePosition(): void {
  if (restTs.value < 1) {
    if (timer !== null) clearInterval(timer);
    timer = null;
    restTs.value = 0;
    return;
  }
  restTs.value = endTs.value - Date.now();
}

async function openPosition(): Promise<void> {
  if (props.pos.url === "" && props.pos.content_id !== 0) {
    await toObcPage(props.pos.content_id);
    return;
  }
  const res = await parseLink(props.pos.url);
  if (res === "post") {
    const postId = Number(props.pos.url.split("/").pop());
    await createPost(postId, props.pos.title);
    return;
  }
  if (res === false) {
    showSnackbar.warn(`未知链接:${props.pos.url}`, 3000);
    return;
  }
  await openUrl(props.pos.url);
}

onUnmounted(() => {
  if (timer !== null) clearInterval(timer);
});
</script>
<style lang="scss" scoped>
@media (prefers-reduced-motion: reduce) {
  .ph-po-left img {
    transition: none;
  }

  .ph-po-left:hover img,
  .ph-po-left:focus-visible img {
    transform: none;
  }
}

.ph-po-card {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: flex-start;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
}

.ph-po-top {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  justify-content: space-between;
  padding: 8px;
  border-bottom: 1px solid var(--common-shadow-2);
}

.ph-po-main {
  position: relative;
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  justify-content: flex-start;
  column-gap: 8px;
}

.ph-po-left {
  position: relative;
  overflow: hidden;
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  padding: 0;
  border: none;
  border-radius: 4px;
  background: var(--box-bg-2);
  cursor: pointer;

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform var(--motion-duration-normal) var(--motion-ease-standard);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  &:hover img,
  &:focus-visible img {
    transform: scale(1.06);
  }
}

.ph-po-right {
  position: relative;
  display: flex;
  min-width: 0;
  height: 100%;
  flex-direction: column;
  align-items: flex-start;
  justify-content: space-between;
}

.ph-po-title {
  overflow: hidden;
  max-width: 100%;
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ph-po-sub {
  font-size: 14px;
  opacity: 0.8;
}

.ph-po-btn {
  background: var(--tgc-btn-1);
  color: var(--btn-text);
  font-family: var(--font-title);
  font-weight: normal;
}

.ph-po-bottom {
  position: relative;
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 8px;
  font-size: 14px;
  gap: 6px;
}

.ph-po-period {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: flex-start;
  column-gap: 4px;
  white-space: nowrap;

  :first-child {
    color: var(--tgc-od-orange);
  }
}

.ph-po-rest {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: flex-end;
  column-gap: 4px;
  white-space: nowrap;

  :first-child {
    color: var(--tgc-od-green);
  }
}
</style>
