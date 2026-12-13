/**
 * 触底检测
 * @since Beta v0.14.2
 */

import { onMounted, onUnmounted, ref, type Ref, type TemplateRef, watch } from "vue";

type ReachBottomReturn = {
  isReachBottom: Ref<boolean>;
};

/**
 * 页面触底检测
 * @since Beta v0.7.7
 * @returns ReachBottomReturn
 */
export function usePageReachBottom(): ReachBottomReturn {
  const isReachBottom = ref<boolean>(false);

  const handleScroll = () => {
    const scrollTop = document.documentElement.scrollTop || document.body.scrollTop;
    const clientHeight = document.documentElement.clientHeight || document.body.clientHeight;
    const scrollHeight = document.documentElement.scrollHeight || document.body.scrollHeight;

    // 检测是否触底
    isReachBottom.value = scrollTop + clientHeight >= scrollHeight - 1; // 减1是为了避免浮点数误差
  };

  // 监听滚动事件
  onMounted(() => {
    window.addEventListener("scroll", handleScroll);
    // 初始检测
    handleScroll();
  });
  onUnmounted(() => {
    window.removeEventListener("scroll", handleScroll);
  });
  return { isReachBottom };
}

/**
 * 元素触底检测
 * @since Beta v0.14.2
 * @param boxRef - 需要检测的元素引用
 * @returns ReachBottomReturn
 */
export function useBoxReachBottom(boxRef: TemplateRef<HTMLElement>): ReachBottomReturn {
  const isReachBottom = ref<boolean>(false);

  watch(
    boxRef,
    (box, _previous, onCleanup) => {
      if (box === null) {
        isReachBottom.value = false;
        return;
      }
      const handleScroll = (): void => {
        isReachBottom.value = box.scrollTop + box.clientHeight >= box.scrollHeight - 1;
      };
      box.addEventListener("scroll", handleScroll);
      onCleanup(() => box.removeEventListener("scroll", handleScroll));
      handleScroll();
    },
    { immediate: true, flush: "post" },
  );

  return { isReachBottom };
}
