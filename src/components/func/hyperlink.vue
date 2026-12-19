<!-- HyperLink Overlay -->
<template>
  <transition name="func-hyperlink">
    <div v-show="show || showOuter" class="hyperlink-overlay" @click.self.prevent="handleOuter">
      <transition name="func-hyperlink-inner">
        <div v-show="showInner" ref="hyperlinkRef" class="hyperlink-box">
          <button
            class="hyperlink-title"
            title="点击保存分享图"
            type="button"
            @click="shareHyperLink()"
          >
            {{ data.name }}
          </button>
          <div class="hyperlink-desc">
            <span v-html="parseHtmlText(data.desc)" />
          </div>
          <div class="hyperlink-id">{{ data.id }}</div>
        </div>
      </transition>
    </div>
  </transition>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { parseHtmlText } from "@utils/common/toolFunc.js";
import TGShare from "@utils/share/TGShare.js";
import { onMounted, onWatcherCleanup, ref, shallowRef, useTemplateRef, watch } from "vue";

import type { HyperLinkParams } from "./hyperlink.js";

const show = ref<boolean>(false);
const showOuter = ref<boolean>(false);
const showInner = ref<boolean>(false);

const props = defineProps<HyperLinkParams>();
const data = shallowRef<HyperLinkParams>(props);
const hyperLinkEl = useTemplateRef<HTMLDivElement>("hyperlinkRef");

watch(
  () => show.value,
  async () => {
    let timer: ReturnType<typeof setTimeout> | undefined = undefined;
    onWatcherCleanup(() => {
      if (timer !== undefined) clearTimeout(timer);
    });
    const delay = (ms: number): Promise<void> =>
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, ms);
      });
    if (show.value) {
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

onMounted(async () => await displayBox(props));

function handleOuter(): void {
  show.value = false;
}

async function displayBox(params: HyperLinkParams): Promise<void> {
  data.value = params;
  show.value = true;
}

async function shareHyperLink(): Promise<void> {
  if (!hyperLinkEl.value) {
    showSnackbar.warn("未捕获到 HyperLinkBox");
    return;
  }
  const fileName = `Hyperlink_${props.id}_${props.name}`;
  await TGShare.modern(fileName, hyperLinkEl.value, 2.5);
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
.func-hyperlink-enter-active {
  transition: opacity var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.func-hyperlink-leave-active {
  transition: opacity var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.func-hyperlink-inner-enter-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-decelerate),
    transform var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.func-hyperlink-inner-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.func-hyperlink-inner-enter-from {
  opacity: 0;
  transform: translateY(8px) scale(0.96);
}

.func-hyperlink-inner-enter-to,
.func-hyperlink-inner-leave-from {
  opacity: 1;
  transform: translateY(0) scale(1);
}

.func-hyperlink-enter-to,
.func-hyperlink-leave-from {
  opacity: 1;
}

.func-hyperlink-enter-from,
.func-hyperlink-leave-to {
  opacity: 0;
}

.func-hyperlink-inner-leave-to {
  opacity: 0;
  transform: translateY(4px) scale(0.97);
}

.hyperlink-overlay {
  position: fixed;
  z-index: var(--tgi-hyperlink);
  top: 0;
  left: 0;
  display: flex;
  width: 100%;
  height: 100%;
  align-items: center;
  justify-content: center;
  -webkit-backdrop-filter: blur(8px);
  backdrop-filter: blur(8px);
}

.hyperlink-box {
  position: relative;
  display: flex;
  width: min(520px, calc(100vw - 32px));
  max-height: 800px;
  flex-direction: column;
  align-items: center;
  justify-content: flex-start;
  padding: 12px 16px 20px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 12px;
  background: var(--app-page-bg);
  box-shadow: 0 8px 24px var(--common-shadow-t-2);
  color: var(--app-page-content);
  row-gap: 8px;
}

.hyperlink-title {
  position: relative;
  overflow: hidden;
  max-width: 100%;
  padding: 2px 6px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--common-text-title);
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  text-overflow: ellipsis;
  white-space: nowrap;

  &:hover {
    background: var(--box-bg-4);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.hyperlink-desc {
  position: relative;
  overflow-y: auto;
  white-space: pre-wrap;

  span {
    :deep(span) {
      filter: var(--gs-filter);
    }
  }
}

.hyperlink-id {
  position: absolute;
  right: 8px;
  bottom: 0;
  font-size: 12px;
  white-space: nowrap;
}

@media (prefers-reduced-motion: reduce) {
  .func-hyperlink-enter-active,
  .func-hyperlink-leave-active,
  .func-hyperlink-inner-enter-active,
  .func-hyperlink-inner-leave-active {
    transition: none;
  }

  .func-hyperlink-inner-enter-from,
  .func-hyperlink-inner-leave-to {
    transform: none;
  }
}
</style>
