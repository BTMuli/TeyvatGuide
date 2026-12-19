<!-- 改变帖子视图 -->
<template>
  <button
    :aria-label="postViewWide ? '切换为窄屏视图' : '切换为宽屏视图'"
    :aria-pressed="!postViewWide"
    :class="{ active: !postViewWide }"
    :title="postViewWide ? '切换为窄屏视图' : '切换为宽屏视图'"
    class="tpw2-box"
    data-html2canvas-ignore
    type="button"
    @click="switchPostWidth()"
  >
    <span class="tpw2-btn">
      <v-icon aria-hidden="true" size="20">
        {{ postViewWide ? "mdi-arrow-collapse-horizontal" : "mdi-arrow-expand-horizontal" }}
      </v-icon>
    </span>
  </button>
</template>
<script lang="ts" setup>
import useAppStore from "@store/app.js";
import { storeToRefs } from "pinia";

const { postViewWide } = storeToRefs(useAppStore());

function switchPostWidth(): void {
  postViewWide.value = !postViewWide.value;
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

@media (prefers-reduced-motion: reduce) {
  .tpw2-box {
    transition: none;

    &.active {
      animation: none;
    }
  }
}

.tpw2-box {
  @include github-styles.github-card;

  position: fixed;
  z-index: 1;
  top: 112px;
  left: 16px;
  display: flex;
  width: 36px;
  height: 36px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  cursor: pointer;
  transition:
    transform var(--motion-duration-fast) var(--motion-ease-standard),
    box-shadow var(--motion-duration-fast) var(--motion-ease-standard),
    background-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:active {
    transform: scale(0.92);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  &.active {
    animation: width-pulse 0.24s var(--motion-ease-decelerate);
    background: var(--tgc-btn-1);
    box-shadow: 1px 3px 6px var(--common-shadow-2);
    color: var(--btn-text);
  }

  &:hover:not(.active) {
    background: var(--box-bg-4);
    transform: scale(1.05);
  }
}

/* stylelint-disable no-descending-specificity */

.dark .tpw2-box {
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

.tpw2-btn {
  position: relative;
  z-index: 1;
  display: flex;
  width: 20px;
  height: 20px;
  align-items: center;
  justify-content: center;
}

@keyframes width-pulse {
  0% {
    transform: scale(1);
  }

  50% {
    transform: scale(1.12);
  }

  100% {
    transform: scale(1);
  }
}
</style>
