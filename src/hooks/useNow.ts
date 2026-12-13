/**
 * 组件内的实时时钟
 * @since Beta v0.14.2
 */

import { onMounted, onUnmounted, ref, type Ref } from "vue";

/**
 * 挂载期间每秒刷新当前时间。
 * @since Beta v0.14.2
 * @returns 当前时间的毫秒时间戳
 */
export function useNow(): Readonly<Ref<number>> {
  const now = ref<number>(Date.now());
  let timer: ReturnType<typeof setInterval>;
  onMounted(() => {
    timer = setInterval(() => {
      now.value = Date.now();
    }, 1000);
  });
  onUnmounted(() => clearInterval(timer));
  return now;
}
