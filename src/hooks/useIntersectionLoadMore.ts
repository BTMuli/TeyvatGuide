/**
 * 基于 IntersectionObserver 的列表分批渲染
 * @since Beta v0.14.2
 */

import {
  computed,
  type ComputedRef,
  ref,
  type Ref,
  type TemplateRef,
  watch,
  watchPostEffect,
} from "vue";

const BATCH_SIZE = 100;

/**
 * 列表更换时恢复首批，在触发节点接近可视区域时追加下一批。
 * @since Beta v0.14.2
 * @param items - 页面筛选并排序后的列表
 * @param loadMoreRef - 列表末尾的触发节点
 * @returns 当前渲染的列表切片及是否还有剩余数据
 */
export function useIntersectionLoadMore<T>(
  items: Readonly<Ref<ReadonlyArray<T>>>,
  loadMoreRef: TemplateRef<HTMLElement>,
): { visibleItems: ComputedRef<Array<T>>; hasMore: ComputedRef<boolean> } {
  const renderedCount = ref<number>(BATCH_SIZE);
  const visibleItems = computed<Array<T>>(() => items.value.slice(0, renderedCount.value));
  const hasMore = computed<boolean>(() => renderedCount.value < items.value.length);

  watch(items, () => {
    renderedCount.value = BATCH_SIZE;
  });

  watchPostEffect((onCleanup) => {
    const target = loadMoreRef.value;
    if (!target || !hasMore.value) return;
    if (typeof IntersectionObserver === "undefined") {
      renderedCount.value = items.value.length;
      return;
    }

    // 切片更新后重新观察，即使触发节点仍在可视区域也能继续加载。
    const count = visibleItems.value.length;
    let active = true;
    const observer = new IntersectionObserver(
      (entries) => {
        if (active && entries.some((entry) => entry.isIntersecting)) {
          renderedCount.value = count + BATCH_SIZE;
        }
      },
      { rootMargin: "360px" },
    );
    observer.observe(target);
    onCleanup(() => {
      active = false;
      observer.disconnect();
    });
  });

  return { visibleItems, hasMore };
}
