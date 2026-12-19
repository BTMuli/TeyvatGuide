<!-- Loading 组件 -->
<template>
  <transition name="func-loading">
    <div v-show="showBox || showOuter" ref="LoadingRef" class="loading-overlay">
      <transition name="func-loading-inner">
        <div v-show="showInner" class="loading-container">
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
      </transition>
    </div>
  </transition>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { getErrorMessage } from "@utils/network/errorMessage.js";
import {
  onMounted,
  onUnmounted,
  onWatcherCleanup,
  ref,
  shallowRef,
  useTemplateRef,
  watch,
} from "vue";

import { LoadingParams } from "./loading.js";

const defaultIcon = "/UI/app/loading.webp";

const props = defineProps<LoadingParams>();

type EmojiItem = Array<string> & { length: 2 };

const showBox = ref<boolean>(false);
const showOuter = ref<boolean>(false);
const showInner = ref<boolean>(false);

const iconUrl = ref<string>(defaultIcon);
const iconKey = ref<string>();
const data = shallowRef<LoadingParams>(props);
const localEmojis = shallowRef<Array<EmojiItem>>([]);
const loadingEl = useTemplateRef<HTMLDivElement>("LoadingRef");

watch(
  () => showBox.value,
  async () => {
    let timer: ReturnType<typeof setTimeout> | undefined = undefined;
    onWatcherCleanup(() => {
      if (timer !== undefined) clearTimeout(timer);
    });
    const delay = (ms: number): Promise<void> =>
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, ms);
      });
    if (showBox.value) {
      showOuter.value = true;
      await delay(100);
      showInner.value = true;
      return;
    }
    await delay(100);
    showInner.value = false;
    await delay(300);
    showOuter.value = false;
  },
);

onMounted(async () => {
  await displayBox(props);
  loadingEl.value?.addEventListener("contextmenu", preventContextMenu);
});
onUnmounted(() => loadingEl.value?.removeEventListener("contextmenu", preventContextMenu));

function preventContextMenu(event: MouseEvent): void {
  event.preventDefault();
}

async function getRandomEmoji(): Promise<void> {
  if (localEmojis.value.length === 0) {
    const emojisRead = localStorage.getItem("emojis");
    if (emojisRead) {
      let tmpArr: Array<EmojiItem> = [];
      for (const [k, v] of Object.entries(JSON.parse(emojisRead))) tmpArr.push([`${k}`, `${v}`]);
      localEmojis.value = tmpArr;
    } else {
      let resp: TGApp.BBS.Emoji.Resp | undefined;
      try {
        const { default: bbsReq } = await import("@req/bbsReq.js");
        resp = await bbsReq.emojis();
        if (resp.retcode !== 0) {
          console.error(resp);
          showSnackbar.error("获取表情包失败！");
          iconUrl.value = defaultIcon;
          return;
        }
      } catch (e) {
        console.error(e);
        showSnackbar.error(`获取表情包失败：${getErrorMessage(e)}`);
        iconUrl.value = defaultIcon;
        return;
      }
      const emojis: Record<string, string> = {};
      for (const series of resp.data.list) {
        for (const emoji of series.list) {
          emojis[emoji.name] = emoji.icon;
        }
      }
      localStorage.setItem("emojis", JSON.stringify(emojis));
      let tmpArr: Array<EmojiItem> = [];
      for (const [k, v] of Object.entries(emojis)) {
        tmpArr.push([k, v]);
        localEmojis.value = tmpArr;
      }
    }
  }
  [iconKey.value, iconUrl.value] =
    localEmojis.value[Math.floor(Math.random() * localEmojis.value.length)];
}

async function displayBox(params: LoadingParams): Promise<void> {
  if (!params.show) {
    showBox.value = false;
    await new Promise<void>((resolve) => setTimeout(resolve, 500));
    data.value = { show: false, title: undefined, subtitle: undefined, empty: undefined };
    await getRandomEmoji();
    return;
  }
  data.value = {
    title: params.title || data.value.title,
    subtitle: params.subtitle || data.value.subtitle,
    empty: params.empty || data.value.empty,
    show: true,
  };
  showBox.value = true;
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
.func-loading-enter-active {
  transition: opacity var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.func-loading-leave-active {
  transition: opacity var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.func-loading-enter-from,
.func-loading-leave-to {
  opacity: 0;
}

.func-loading-enter-to,
.func-loading-leave-from {
  opacity: 1;
}

.func-loading-inner-enter-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-decelerate),
    transform var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.func-loading-inner-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.func-loading-inner-enter-from {
  opacity: 0;
  transform: translateY(8px) scale(0.96);
}

.func-loading-inner-enter-to,
.func-loading-inner-leave-from {
  opacity: 1;
  transform: translateY(0) scale(1);
}

.func-loading-inner-leave-to {
  opacity: 0;
  transform: translateY(4px) scale(0.97);
}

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

@media (prefers-reduced-motion: reduce) {
  .func-loading-enter-active,
  .func-loading-leave-active,
  .func-loading-inner-enter-active,
  .func-loading-inner-leave-active {
    transition: none;
  }

  .func-loading-inner-enter-from,
  .func-loading-inner-leave-to {
    transform: none;
  }

  .loading-circle > div:first-child,
  .loading-circle > div:last-child {
    animation: none;
    transform: translate(-50%, -50%);
  }
}
</style>
