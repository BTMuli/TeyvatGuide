<template>
  <button
    :aria-label="isPined ? '取消窗口置顶' : '窗口置顶'"
    :aria-pressed="isPined"
    :class="{ active: isPined }"
    :title="isPined ? '取消置顶' : '窗口置顶'"
    class="tpw-box"
    data-html2canvas-ignore
    type="button"
    @click="switchPin()"
  >
    <span class="tpw-btn">
      <v-icon aria-hidden="true" size="20">
        {{ isPined ? "mdi-pin-off" : "mdi-pin" }}
      </v-icon>
    </span>
  </button>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { onMounted, ref } from "vue";

const isPined = ref<boolean>(false);

onMounted(async () => (isPined.value = await getCurrentWindow().isAlwaysOnTop()));

async function switchPin(): Promise<void> {
  isPined.value = !isPined.value;
  await getCurrentWindow().setAlwaysOnTop(isPined.value);
  showSnackbar.success(isPined.value ? "已将窗口置顶！" : "已经取消窗口置顶!");
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

@media (prefers-reduced-motion: reduce) {
  .tpw-box {
    transition: none;

    &.active {
      animation: none;
    }
  }
}

.tpw-box {
  @include github-styles.github-card;

  position: fixed;
  z-index: 1;
  top: 64px;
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
    animation: pin-pulse 0.24s var(--motion-ease-decelerate);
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

.dark .tpw-box {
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

.tpw-btn {
  position: relative;
  z-index: 1;
  display: flex;
  width: 20px;
  height: 20px;
  align-items: center;
  justify-content: center;
  rotate: 30deg;
}

@keyframes pin-pulse {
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
