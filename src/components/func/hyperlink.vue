<!-- HyperLink Overlay -->
<template>
  <Transition name="func-hyperlink">
    <div v-show="show" class="hyperlink-overlay" @click.self.prevent="handleOuter">
      <div ref="hyperlinkRef" class="hyperlink-box">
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
    </div>
  </Transition>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { parseHtmlText } from "@utils/common/toolFunc.js";
import TGShare from "@utils/share/TGShare.js";
import { ref, shallowRef, useTemplateRef } from "vue";

import type { HyperLinkParams } from "./hyperlink.js";

const show = ref<boolean>(false);

const data = shallowRef<HyperLinkParams>({ id: "", name: "", desc: "" });
const hyperLinkEl = useTemplateRef<HTMLDivElement>("hyperlinkRef");

function handleOuter(): void {
  show.value = false;
}

function displayBox(params: HyperLinkParams): Promise<void> {
  data.value = params;
  show.value = true;
  return Promise.resolve();
}

async function shareHyperLink(): Promise<void> {
  if (!hyperLinkEl.value) {
    showSnackbar.warn("未捕获到 HyperLinkBox");
    return;
  }
  const fileName = `Hyperlink_${data.value.id}_${data.value.name}`;
  await TGShare.modern(fileName, hyperLinkEl.value, 2.5, false, {
    onCloneNode(cloned) {
      if (!(cloned instanceof HTMLElement)) return;
      const title = cloned.querySelector<HTMLElement>(".hyperlink-title");
      if (!title) return;
      title.style.textDecoration = "none";
      title.style.outline = "none";
    },
  });
}

defineExpose({ displayBox });
</script>
<style lang="scss" scoped>
@use "./overlay-motion.scss" as motion;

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
    text-decoration: underline;
    text-underline-offset: 4px;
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

@include motion.overlay("func-hyperlink", ".hyperlink-box");
</style>
