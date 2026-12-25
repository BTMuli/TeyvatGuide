<!-- Loading 组件 -->
<template>
  <Transition name="func-loading" @before-enter="handleBeforeEnter" @after-leave="handleAfterLeave">
    <div v-show="showBox" class="loading-overlay" @contextmenu.prevent>
      <div class="loading-container">
        <div class="loading-box">
          <!-- TODO: 适配长title -->
          <div class="loading-title">
            <span>{{ data.title }}</span>
            <div v-show="!data.empty" class="loading-circle">
              <div />
              <div />
            </div>
          </div>
          <div v-show="data.subtitle && data.subtitle !== ''" class="loading-subtitle">
            {{ data.subtitle }}
          </div>
          <div class="loading-img">
            <img v-if="data.empty" alt="empty" src="/UI/app/empty.webp" />
            <img v-else :src="iconUrl" :title="iconKey" alt="loading" />
          </div>
        </div>
      </div>
    </div>
  </Transition>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { getErrorMessage } from "@utils/network/errorMessage.js";
import { ref, shallowRef } from "vue";

import type { LoadingParams } from "./loading.js";

const defaultIcon = "/UI/app/loading.webp";

type EmojiItem = Array<string> & { length: 2 };

const showBox = ref<boolean>(false);

const iconUrl = ref<string>(defaultIcon);
const iconKey = ref<string>();
const data = shallowRef<LoadingParams>({ show: false });
const localEmojis = shallowRef<Array<EmojiItem>>([]);
let closePromise: Promise<void> | undefined;
let closeResolve: (() => void) | undefined;
let hasRendered = false;
let emojiRequestId = 0;

function toEmojiEntries(emojis: Record<string, unknown>): Array<EmojiItem> {
  return Object.entries(emojis).map(([key, value]) => [`${key}`, `${value}`]);
}

function flattenEmojiSeries(
  seriesList: TGApp.BBS.Emoji.Resp["data"]["list"],
): Record<string, string> {
  const emojis: Record<string, string> = {};
  for (const series of seriesList) {
    for (const emoji of series.list) emojis[emoji.name] = emoji.icon;
  }
  return emojis;
}

function handleEmojiLoadFailure(requestId: number, message: string): void {
  if (showBox.value || requestId !== emojiRequestId) return;
  showSnackbar.error(message);
  iconUrl.value = defaultIcon;
}

async function fetchRemoteEmojis(requestId: number): Promise<Array<EmojiItem> | undefined> {
  try {
    const { default: bbsReq } = await import("@req/bbsReq.js");
    const resp = await bbsReq.emojis();
    if (resp.retcode !== 0) {
      console.error(resp);
      handleEmojiLoadFailure(requestId, "获取表情包失败！");
      return undefined;
    }
    const emojis = flattenEmojiSeries(resp.data.list);
    localStorage.setItem("emojis", JSON.stringify(emojis));
    return toEmojiEntries(emojis);
  } catch (e) {
    console.error(e);
    handleEmojiLoadFailure(requestId, `获取表情包失败：${getErrorMessage(e)}`);
    return undefined;
  }
}

async function ensureLocalEmojis(requestId: number): Promise<boolean> {
  if (localEmojis.value.length > 0) return true;
  const emojisRead = localStorage.getItem("emojis");
  if (emojisRead) {
    localEmojis.value = toEmojiEntries(JSON.parse(emojisRead));
    return localEmojis.value.length > 0;
  }
  const fetched = await fetchRemoteEmojis(requestId);
  if (fetched === undefined) return false;
  localEmojis.value = fetched;
  return fetched.length > 0;
}

async function getRandomEmoji(requestId: number): Promise<void> {
  if (!(await ensureLocalEmojis(requestId))) return;
  const emoji = localEmojis.value[Math.floor(Math.random() * localEmojis.value.length)];
  if (showBox.value || requestId !== emojiRequestId || emoji === undefined) return;
  [iconKey.value, iconUrl.value] = emoji;
}

function openLoading(params: LoadingParams): void {
  if (!showBox.value) emojiRequestId++;
  finishClose();
  const current = showBox.value ? data.value : { show: false };
  data.value = {
    title: params.title ?? current.title,
    subtitle: params.subtitle ?? current.subtitle,
    empty: params.empty ?? current.empty,
    show: true,
  };
  showBox.value = true;
}

async function closeLoading(): Promise<void> {
  if (closePromise !== undefined) return await closePromise;
  if (!showBox.value) return;
  showBox.value = false;
  // 同一轮更新中打开又关闭时，Vue 不会触发退场钩子。
  if (!hasRendered) return;
  closePromise = new Promise<void>((resolve) => {
    closeResolve = resolve;
  });
  return closePromise;
}

async function displayBox(params: LoadingParams): Promise<void> {
  if (params.show) {
    openLoading(params);
    return;
  }
  await closeLoading();
}

function finishClose(): void {
  closeResolve?.();
  closeResolve = undefined;
  closePromise = undefined;
}

function handleBeforeEnter(): void {
  hasRendered = true;
}

function handleAfterLeave(): void {
  if (showBox.value) return;
  hasRendered = false;
  data.value = { show: false };
  finishClose();
  // 切换下次显示的表情不阻塞关闭，缓存异常也不能影响后续加载。
  void getRandomEmoji(emojiRequestId).catch((error) => console.error(error));
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
@use "./overlay-motion.scss" as motion;

.loading-overlay {
  position: fixed;
  z-index: var(--tgi-loading);
  top: 0;
  left: 0;
  display: flex;
  width: 100%;
  height: 100%;
  align-items: center;
  justify-content: center;
  backdrop-filter: blur(10px);
  background: #00000080;
}

.loading-container {
  display: flex;
  width: min(800px, calc(100vw - 32px));
  min-height: 300px;
  box-sizing: border-box;
  padding: 16px;
  border-radius: 12px;
  background: #ffffff0d;
  box-shadow: 0 8px 24px #00000080;
}

.loading-box {
  display: flex;
  width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 12px;
  border: var(--tgc-yellow-3) 1px solid;
  border-radius: 8px;
  color: var(--tgc-yellow-2);
}

.loading-title {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: center;
  column-gap: 8px;
  font-family: var(--font-title);
  font-size: 1.75rem;
  font-weight: normal;
  word-break: break-all;
}

.loading-subtitle {
  position: relative;
  width: 100%;
  max-width: 100%;
  height: 25px;
  box-sizing: border-box;
  padding: 0 20px;
  font-size: 1rem;
  text-align: center;
  word-break: break-all;
}

.loading-img {
  display: flex;
  width: 100%;
  height: 160px;
  align-items: center;
  justify-content: center;

  img {
    max-width: 100%;
    max-height: 160px;
    border-radius: 4px;
    aspect-ratio: 1;
  }
}

/* loading */

.loading-circle,
.loading-circle > div {
  position: relative;
  box-sizing: border-box;
}

.loading-circle {
  display: block;
  width: 32px;
  height: 32px;
  color: #f4d8a8ff;
  font-size: 0;
}

.loading-circle > div {
  position: absolute;
  top: 50%;
  left: 50%;
  display: inline-block;
  border: 0 solid currentcolor;
  border-radius: 100%;
  background-color: currentcolor;
  float: none;
}

.loading-circle > div:first-child {
  position: absolute;
  width: 32px;
  height: 32px;
  border-width: 2px;
  border-style: solid;
  border-right-color: transparent;
  border-left-color: transparent;
  animation: ball-clip-rotate-pulse-rotate 1s cubic-bezier(0.09, 0.57, 0.49, 0.9) infinite;
  background: transparent;
}

.loading-circle > div:last-child {
  width: 16px;
  height: 16px;
  animation: ball-clip-rotate-pulse-scale 1s cubic-bezier(0.09, 0.57, 0.49, 0.9) infinite;
}

@keyframes ball-clip-rotate-pulse-rotate {
  0% {
    transform: translate(-50%, -50%) rotate(0deg);
  }

  50% {
    transform: translate(-50%, -50%) rotate(180deg);
  }

  100% {
    transform: translate(-50%, -50%) rotate(360deg);
  }
}

@keyframes ball-clip-rotate-pulse-scale {
  0%,
  100% {
    opacity: 1;
    transform: translate(-50%, -50%) scale(1);
  }

  30% {
    opacity: 0.3;
    transform: translate(-50%, -50%) scale(0.15);
  }
}

@include motion.overlay("func-loading", ".loading-container");

@media (prefers-reduced-motion: reduce) {
  .loading-circle > div:first-child,
  .loading-circle > div:last-child {
    animation: none;
    transform: translate(-50%, -50%);
  }
}
</style>
