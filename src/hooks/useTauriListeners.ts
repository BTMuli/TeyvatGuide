/**
 * Tauri 监听生命周期管理。
 * @since Beta v0.14.2
 */
import type { UnlistenFn } from "@tauri-apps/api/event";
import { onUnmounted } from "vue";

/**
 * 收集并在组件卸载时释放 Tauri 监听。
 * @since Beta v0.14.2
 * @returns 注册监听的跟踪函数
 */
export function useTauriListeners(): (registration: Promise<UnlistenFn>) => Promise<void> {
  const listeners = new Set<UnlistenFn>();
  let disposed = false;

  onUnmounted(() => {
    disposed = true;
    for (const unlisten of listeners) {
      unlisten();
    }
    listeners.clear();
  });

  return async (registration: Promise<UnlistenFn>): Promise<void> => {
    const unlisten = await registration;
    if (disposed) {
      unlisten();
      return;
    }
    listeners.add(unlisten);
  };
}
