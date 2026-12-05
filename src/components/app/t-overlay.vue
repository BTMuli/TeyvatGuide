<!-- 基础悬浮窗组件 -->
<template>
  <transition
    appear
    enter-from-class="tolo-enter-from"
    name="tolo"
    @after-enter="emits('afterEnter')"
    @after-leave="handleAfterLeave"
  >
    <div v-if="showTolo" class="tolo-box" @click.self.prevent="toClick()">
      <transition appear enter-from-class="toli-enter-from" name="toli">
        <slot v-if="showToli" />
      </transition>
    </div>
  </transition>
</template>
<script lang="ts" setup>
import { useOverlayVisibility } from "@hooks/useOverlayState.js";
import { onWatcherCleanup, ref, watch } from "vue";

type TolProps = {
  /** 背景 blur */
  blurVal?: string;
  /** 点击外部关闭 */
  outerClose?: boolean;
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
  outerClose: true,
  topOffset: "0px",
  zIndex: 100,
});

const emits = defineEmits<TolEmits>();
const model = defineModel<boolean>({ default: false });
const showTolo = ref<boolean>(false);
const showToli = ref<boolean>(false);
const overlayMounted = ref<boolean>(false);

// 让页面级动效在遮罩显示期间暂停，避免背景持续重绘拖慢遮罩合成
useOverlayVisibility(() => overlayMounted.value);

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

.tolo-box {
  position: fixed;
  z-index: v-bind(zIndex); /* stylelint-disable-line value-keyword-case */
  top: v-bind(topOffset); /* stylelint-disable-line value-keyword-case */
  left: 0;
  display: flex;
  overflow: hidden;
  width: 100%;
  height: calc(100% - v-bind(topOffset)); /* stylelint-disable-line value-keyword-case */
  align-items: center;
  justify-content: center;
  -webkit-backdrop-filter: blur(v-bind(blurVal)); /* stylelint-disable-line value-keyword-case */
  backdrop-filter: blur(v-bind(blurVal)); /* stylelint-disable-line value-keyword-case */
  background: #00000080;
}
</style>
