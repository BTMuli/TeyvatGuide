<!-- 基础悬浮窗组件 -->
<template>
  <transition
    appear
    :enter-from-class="outerEnterFromClass"
    :name="outerTransitionName"
    @after-enter="emits('afterEnter')"
    @after-leave="handleAfterLeave"
  >
    <div v-if="showTolo" class="tolo-box" @click.self.prevent="toClick()">
      <transition appear :enter-from-class="innerEnterFromClass" :name="innerTransitionName">
        <slot v-if="showToli" />
      </transition>
    </div>
  </transition>
</template>
<script lang="ts" setup>
import { useOverlayVisibility } from "@hooks/useOverlayState.js";
import useAppStore from "@store/app.js";
import { webviewWindow } from "@tauri-apps/api";
import { SIDEBAR_RAIL_WIDTH, SIDEBAR_WIDTH } from "@utils/app/TGSidebar.js";
import { storeToRefs } from "pinia";
import { computed, onWatcherCleanup, ref, watch } from "vue";

/**
 * 基础悬浮窗属性
 * @since Beta v0.14.4
 */
type TolProps = {
  /** 背景 blur */
  blurVal?: string;
  /** 动效风格：legacy 保留角色详情缩放效果，fluent 为 Fluent 2 柔顺过渡 */
  motion?: "legacy" | "fluent";
  /** 点击外部关闭 */
  outerClose?: boolean;
  /**
   * 浮窗左侧偏移
   * @remarks 传 `auto` 时在主窗口按侧栏当前宽度偏移，其他窗口不偏移
   */
  leftOffset?: string;
  /** 浮窗顶部偏移 */
  topOffset?: string;
  /** zIndex */
  zIndex?: number;
};

type TolEmits = {
  /** 进入动画结束 */
  afterEnter: [];
  /** 离开动画结束 */
  afterLeave: [];
};

const props = withDefaults(defineProps<TolProps>(), {
  blurVal: "20px",
  leftOffset: "0px",
  motion: "legacy",
  outerClose: true,
  topOffset: "0px",
  zIndex: 100,
});

/** 主窗口标签，仅主窗口渲染侧边栏 */
const MAIN_WINDOW_LABEL = "TeyvatGuide";

const isMainWindow = webviewWindow.getCurrentWebviewWindow().label === MAIN_WINDOW_LABEL;
const { sidebar } = storeToRefs(useAppStore());

/**
 * 实际生效的左侧偏移，`auto` 时主窗口按侧栏当前宽度取值
 * @since Beta v0.14.2
 */
const resolvedLeftOffset = computed<string>(() => {
  if (props.leftOffset !== "auto") return props.leftOffset;
  if (!isMainWindow) return "0px";
  return `${sidebar.value.collapse ? SIDEBAR_RAIL_WIDTH : SIDEBAR_WIDTH}px`;
});

const emits = defineEmits<TolEmits>();
const model = defineModel<boolean>({ default: false });
const showTolo = ref<boolean>(false);
const showToli = ref<boolean>(false);
const overlayMounted = ref<boolean>(false);

// 让页面级动效在遮罩显示期间暂停，避免背景持续重绘拖慢遮罩合成
useOverlayVisibility(() => overlayMounted.value);

const outerTransitionName = computed<string>(() =>
  props.motion === "fluent" ? "tolo-fluent" : "tolo",
);
const innerTransitionName = computed<string>(() =>
  props.motion === "fluent" ? "toli-fluent" : "toli",
);
const outerEnterFromClass = computed<string>(() =>
  props.motion === "fluent" ? "tolo-fluent-enter-from" : "tolo-enter-from",
);
const innerEnterFromClass = computed<string>(() =>
  props.motion === "fluent" ? "toli-fluent-enter-from" : "toli-enter-from",
);

watch(
  () => model.value,
  async () => {
    let timer: ReturnType<typeof setTimeout> | undefined = undefined;
    onWatcherCleanup(() => {
      if (timer !== undefined) clearTimeout(timer);
    });
    const delay = (ms: number): Promise<void> =>
      new Promise<void>((resolve) => {
        timer = setTimeout(resolve, ms);
      });
    if (model.value) {
      overlayMounted.value = true;
      showTolo.value = true;
      showToli.value = true;
      return;
    }
    // 初始即为关闭时无需走离场动画，避免无谓延迟
    if (!showTolo.value && !showToli.value) return;
    if (props.motion === "fluent") {
      showToli.value = false;
      await delay(160);
      showTolo.value = false;
      return;
    }
    await delay(100);
    showToli.value = false;
    await delay(300);
    showTolo.value = false;
  },
  { immediate: true },
);

function toClick(): void {
  // 当且仅当 outerClose === false 时不处理
  if (props.outerClose !== undefined && !props.outerClose) return;
  model.value = false;
}

function handleAfterLeave(): void {
  overlayMounted.value = false;
  emits("afterLeave");
}
</script>
<style lang="scss" scoped>
.tolo-enter-active,
.tolo-leave-active {
  transition: opacity 0.3s;
}

.toli-enter-active {
  transition:
    opacity 0.3s,
    transform 0.3s;
}

.toli-leave-active {
  transition:
    opacity 0.5s ease-in-out,
    transform 0.5s ease-in-out;
}

.tolo-enter-from,
.toli-enter-from {
  opacity: 0;
}

.toli-enter-from {
  transform: scale(1.5);
}

.tolo-enter-to,
.toli-enter-to {
  opacity: 1;
}

.toli-enter-to {
  transform: scale(1);
}

.tolo-leave-from {
  opacity: 1;
}

.tolo-leave-to {
  opacity: 0;
}

.toli-leave-from {
  opacity: 1;
  transform: scale(1);
}

.toli-leave-to {
  opacity: 0;
  transform: scale(0);
}

.tolo-fluent-enter-active {
  transition: opacity var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.tolo-fluent-leave-active {
  transition: opacity var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.tolo-fluent-enter-from,
.tolo-fluent-leave-to {
  opacity: 0;
}

.toli-fluent-enter-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-decelerate),
    transform var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.toli-fluent-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.toli-fluent-enter-from {
  opacity: 0;
  transform: translateY(8px) scale(0.96);
}

.toli-fluent-leave-to {
  opacity: 0;
  transform: translateY(4px) scale(0.97);
}

@media (prefers-reduced-motion: reduce) {
  .tolo-fluent-enter-active,
  .tolo-fluent-leave-active,
  .toli-fluent-enter-active,
  .toli-fluent-leave-active {
    transition: none;
  }

  .toli-fluent-enter-from,
  .toli-fluent-leave-to {
    transform: none;
  }
}

.tolo-box {
  position: fixed;
  z-index: v-bind(zIndex); /* stylelint-disable-line value-keyword-case */
  top: v-bind(topOffset); /* stylelint-disable-line value-keyword-case */
  left: v-bind(resolvedLeftOffset); /* stylelint-disable-line value-keyword-case */
  display: flex;
  overflow: hidden;
  width: calc(100% - v-bind(resolvedLeftOffset)); /* stylelint-disable-line value-keyword-case */
  height: calc(100% - v-bind(topOffset)); /* stylelint-disable-line value-keyword-case */
  align-items: center;
  justify-content: center;
  -webkit-backdrop-filter: blur(v-bind(blurVal)); /* stylelint-disable-line value-keyword-case */
  backdrop-filter: blur(v-bind(blurVal)); /* stylelint-disable-line value-keyword-case */
  background: #00000080;
}
</style>
