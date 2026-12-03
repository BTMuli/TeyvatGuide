/**
 * 浮层遮罩打开状态
 * @since Beta v0.14.2
 */

import { computed, onScopeDispose, ref, watch } from "vue";
import type { ComputedRef, WatchSource } from "vue";

const openOverlayCount = ref<number>(0);
const isOverlayOpen = computed<boolean>(() => openOverlayCount.value > 0);

/**
 * 页面滚动锁定前的根节点与主体样式快照。
 * @since Beta v0.14.2
 */
type ScrollLockSnapshot = {
  bodyOverflow: string;
  bodyOverflowPriority: string;
  rootOverflow: string;
  rootOverflowPriority: string;
  rootScrollbarGutter: string;
  rootScrollbarGutterPriority: string;
};

let scrollLockSnapshot: ScrollLockSnapshot | undefined;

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
    if (openOverlayCount.value === 1 && open) lockDocumentScroll();
    if (openOverlayCount.value === 0 && !open) unlockDocumentScroll();
  }

  watch(visible, syncOverlayOpen, { flush: "sync", immediate: true });
  onScopeDispose(() => syncOverlayOpen(false));
}

/**
 * 锁定根页面滚动，保留浮层内容区域的独立滚动。
 * @since Beta v0.14.2
 */
function lockDocumentScroll(): void {
  if (scrollLockSnapshot !== undefined || typeof document === "undefined") return;
  const root = document.documentElement;
  const body = document.body;
  if (!body) return;
  const scrollbarWidth =
    typeof window === "undefined" ? 0 : Math.max(0, window.innerWidth - root.clientWidth);
  scrollLockSnapshot = {
    bodyOverflow: body.style.getPropertyValue("overflow"),
    bodyOverflowPriority: body.style.getPropertyPriority("overflow"),
    rootOverflow: root.style.getPropertyValue("overflow"),
    rootOverflowPriority: root.style.getPropertyPriority("overflow"),
    rootScrollbarGutter: root.style.getPropertyValue("scrollbar-gutter"),
    rootScrollbarGutterPriority: root.style.getPropertyPriority("scrollbar-gutter"),
  };
  if (scrollbarWidth > 0) root.style.setProperty("scrollbar-gutter", "stable");
  root.style.setProperty("overflow", "hidden");
  body.style.setProperty("overflow", "hidden");
}

/**
 * 恢复根页面滚动样式。
 * @since Beta v0.14.2
 */
function unlockDocumentScroll(): void {
  const snapshot = scrollLockSnapshot;
  if (snapshot === undefined || typeof document === "undefined") return;
  const root = document.documentElement;
  const body = document.body;
  root.style.setProperty("overflow", snapshot.rootOverflow, snapshot.rootOverflowPriority);
  root.style.setProperty(
    "scrollbar-gutter",
    snapshot.rootScrollbarGutter,
    snapshot.rootScrollbarGutterPriority,
  );
  if (body)
    body.style.setProperty("overflow", snapshot.bodyOverflow, snapshot.bodyOverflowPriority);
  scrollLockSnapshot = undefined;
}
