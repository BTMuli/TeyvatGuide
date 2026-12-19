<!-- 回顶组件 -->
<template>
  <transition name="fade">
    <button
      v-show="canTop"
      aria-label="返回顶部"
      class="back-top"
      title="返回顶部"
      type="button"
      @click="handleScrollTop"
    >
      <img alt="" aria-hidden="true" src="@/assets/icons/back-top.svg" />
    </button>
  </transition>
</template>
<script lang="ts" setup>
import { onMounted, onUnmounted, ref } from "vue";

const scrollTop = ref<number>(0);
const canTop = ref<boolean>(false);

function handleScroll(): void {
  scrollTop.value = document.documentElement.scrollTop || document.body.scrollTop;
  canTop.value = scrollTop.value > 500;
  if (!canTop.value) {
    const scrollHeight = document.documentElement.scrollHeight || document.body.scrollHeight;
    const clientHeight = document.documentElement.clientHeight || document.body.clientHeight;
    canTop.value = scrollHeight - clientHeight - scrollTop.value <= 0;
  }
}

function handleScrollTop(): void {
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    window.scrollTo({ top: 0, behavior: "instant" });
    scrollTop.value = 0;
    canTop.value = false;
    return;
  }
  window.scrollTo({ top: 0, behavior: "smooth" });
}

onMounted(() => window.addEventListener("scroll", handleScroll, { passive: true }));
onUnmounted(() => window.removeEventListener("scroll", handleScroll));
</script>
<style lang="scss" scoped>
.back-top {
  position: fixed;
  z-index: var(--tgi-top);
  right: 12px;
  bottom: 12px;
  display: flex;
  width: 40px;
  height: 40px;
  padding: 0;
  border: 1px solid var(--common-shadow-1);
  border-radius: 50%;
  background: transparent;
  box-shadow: 0 2px 8px var(--common-shadow-2);
  cursor: pointer;
  transition:
    transform var(--motion-duration-fast) var(--motion-ease-standard),
    box-shadow var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    box-shadow: 0 4px 12px var(--common-shadow-4);
    transform: scale(1.1);
  }

  &:active {
    transform: scale(0.94);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  img {
    width: 100%;
    height: 100%;
    border-radius: 50%;
  }
}

/* 动画 */

.fade-enter-active,
.fade-leave-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-standard),
    transform var(--motion-duration-normal) var(--motion-ease-standard);
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
  transform: translateY(8px) scale(0.92);
}

@media (prefers-reduced-motion: reduce) {
  .back-top,
  .fade-enter-active,
  .fade-leave-active {
    transition: none;
  }

  .fade-enter-from,
  .fade-leave-to {
    transform: none;
  }
}
</style>
