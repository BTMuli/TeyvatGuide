/**
 * 浮层遮罩打开状态
 * @since Beta v0.14.2
 */

import { computed, onScopeDispose, ref, watch } from "vue";
import type { ComputedRef, WatchSource } from "vue";

const openOverlayCount = ref<number>(0);
const isOverlayOpen = computed<boolean>(() => openOverlayCount.value > 0);

/**
 * 获取浮层遮罩是否打开；页面级动效可据此暂停背景更新。
 * @since Beta v0.14.2
 * @returns 是否有任意浮层遮罩处于打开状态
 */
export function useOverlayOpenState(): ComputedRef<boolean> {
  return isOverlayOpen;
}

/**
 * 按浮层可见状态维护打开计数，组件销毁时自动注销。
 * @since Beta v0.14.2
 * @param visible - 浮层是否可见的响应式来源
 */
export function useOverlayVisibility(visible: WatchSource<boolean>): void {
  let registered = false;

  /**
   * 同步当前实例的打开状态与全局计数。
   * @since Beta v0.14.2
   * @param open - 当前实例是否打开
   */
  function syncOverlayOpen(open: boolean): void {
    if (open === registered) return;
    registered = open;
    openOverlayCount.value = Math.max(0, openOverlayCount.value + (open ? 1 : -1));
  }

  watch(visible, syncOverlayOpen, { flush: "sync" });
  onScopeDispose(() => syncOverlayOpen(false));
}
