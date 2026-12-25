<template>
  <div ref="thcRef" class="thc-share">
    <div class="thc-container">
      <div class="thc-title">
        <button class="thc-title-btn" title="点击生成分享" type="button" @click="share()">
          <slot name="title">{{ props.title }}</slot>
        </button>
        <slot name="title-action" />
      </div>
      <div v-if="append" class="thc-append">
        <slot name="title-append" />
      </div>
      <div class="thc-box">
        <slot name="default" />
      </div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import showLoading from "@comp/func/loading.js";
import TGShare, { generateShareImg } from "@utils/share/TGShare.js";
import { useTemplateRef } from "vue";

/** 首页组件参数 */
type PhCompCardProps = {
  /** 标题 */
  title?: string;
  /** 是否显示append */
  append?: boolean;
  /** 使用 TGShare.modern 截图 */
  modernShare?: boolean;
  /** 是否显示 modern 分享进度 */
  shareProgress?: boolean;
  /** 分享文件名 */
  shareTitle?: string;
};

const props = defineProps<PhCompCardProps>();

const thcEl = useTemplateRef<HTMLDivElement>("thcRef");

async function share(): Promise<void> {
  if (!thcEl.value) return;
  const fileName = props.shareTitle ?? `HomeComp_${props.title}`;

  await showLoading.start("正在生成分享图片", fileName);
  try {
    if (props.modernShare) {
      const options = props.shareProgress ? { onProgress: showLoading.share() } : undefined;
      await TGShare.modern(fileName, thcEl.value, 2, false, options);
      return;
    }
    await generateShareImg(fileName, thcEl.value);
  } finally {
    await showLoading.end();
  }
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.thc-share {
  padding-top: 16px;
  margin-top: 8px;
}

.thc-container {
  @include github-styles.github-card;

  position: relative;
  min-height: 100px;
  box-sizing: border-box;
  padding: 24px 8px 8px;
  border-radius: 4px;
}

.dark .thc-container {
  @include github-styles.github-card("dark");
}

.thc-title,
.thc-append {
  position: absolute;
  top: -16px;
  display: flex;
  height: 32px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 0 10px;
  border: 1px solid var(--tgc-od-white);
  border-radius: 4px;
  background: var(--tgc-od-blue);
  font-family: var(--font-title);
  font-weight: normal;
  white-space: nowrap;
}

.thc-title {
  left: 8px;
  color: var(--tgc-white-1);
  column-gap: 8px;
  font-size: 20px;
}

.thc-title-btn {
  display: inline-flex;
  height: 100%;
  align-items: center;
  padding: 0;
  border: none;
  border-radius: 2px;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font-family: var(--font-title);
  font-size: inherit;
  font-weight: normal;
  white-space: nowrap;

  &:focus-visible {
    outline: 2px solid var(--tgc-white-1);
    outline-offset: 2px;
  }
}

.thc-append {
  right: 8px;
  color: var(--tgc-white-1);
  font-size: 16px;
}
</style>
