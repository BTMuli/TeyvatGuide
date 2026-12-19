/**
 * 桌面窗口首次显示、跨屏适配与回正偏好。
 * @since Beta v0.14.4
 */

import { type Event, listen } from "@tauri-apps/api/event";
import { getCurrentWindow, type Window as TauriWindow } from "@tauri-apps/api/window";
import {
  centerWindowOnCurrentMonitor,
  resizeWindow,
  resizeWindowOnMonitorChange,
  setWindowPos,
} from "@utils/app/TGWindow.js";
import TGLogger from "@utils/system/TGLogger.js";
import { onUnmounted, type Ref } from "vue";

import { useTauriListeners } from "./useTauriListeners.js";

/**
 * 同一批事件中，偏好切换和文本缩放都会重新计算当前显示器的尺寸。
 * @since Beta v0.14.2
 */
type ResizeRequest = "monitor" | "textScale" | "preference";

const priority: Record<ResizeRequest, number> = { monitor: 1, textScale: 2, preference: 3 };

/**
 * 管理窗口首次显示前的尺寸适配和后续显示器变化。
 * @since Beta v0.14.2
 * @param isMain - 当前是否为主窗口
 * @param needResize - 主窗口保存的回正偏好
 * @returns 调整并显示当前窗口、启动监听的函数
 */
export function useWindowResize(
  isMain: Readonly<Ref<boolean>>,
  needResize: Readonly<Ref<string>>,
): (win: TauriWindow) => Promise<void> {
  const track = useTauriListeners();
  let localPreference: boolean | null = null;
  let pending: ResizeRequest | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let running = false;
  let disposed = false;

  onUnmounted(() => {
    disposed = true;
    pending = null;
    if (timer !== null) clearTimeout(timer);
  });

  /**
   * 子窗口只在内存中接收偏好，避免把旧的应用设置写回共享存储。
   * @since Beta v0.14.2
   * @returns 是否启用窗口回正
   */
  function enabled(): boolean {
    return localPreference ?? needResize.value !== "false";
  }

  /**
   * 合并短时间内的请求，执行期间收到的事件交由当前任务继续处理。
   * @since Beta v0.14.2
   * @param request - 适配原因
   */
  function schedule(request: ResizeRequest): void {
    if (disposed) return;
    if (pending === null || priority[request] > priority[pending]) pending = request;
    if (timer !== null || running) return;
    timer = setTimeout(() => {
      timer = null;
      void flush();
    }, 100);
  }

  /**
   * 仅在用户主动切换偏好时重新定位普通窗口。
   * @since Beta v0.14.4
   * @param request - 本次优先处理的请求
   */
  async function apply(request: ResizeRequest): Promise<void> {
    const autoResize = enabled();
    if (request === "monitor") {
      await resizeWindowOnMonitorChange(autoResize);
    } else if (request === "textScale") {
      await resizeWindow(autoResize);
    } else if (!autoResize) {
      await setWindowPos();
    } else {
      await resizeWindow();
      if (disposed) return;
      const win = getCurrentWindow();
      if ((await win.isMaximized()) || (await win.isFullscreen()) || disposed) return;
      await centerWindowOnCurrentMonitor();
    }
  }

  /**
   * 串行处理窗口调整，单次失败后仍继续处理新请求。
   * @since Beta v0.14.2
   */
  async function flush(): Promise<void> {
    running = true;
    try {
      while (!disposed && pending !== null) {
        const request = pending;
        pending = null;
        try {
          await apply(request);
        } catch (error) {
          await TGLogger.Error(`[App][windowResize] ${String(error)}`).catch(console.error);
        }
      }
    } finally {
      running = false;
    }
  }

  /**
   * 首次适配并显示窗口，完成初始定位后监听显示器变化。
   * @since Beta v0.14.4
   * @param win - 当前窗口
   */
  async function showAndWatch(win: TauriWindow): Promise<void> {
    if (disposed) return;
    if (enabled()) await resizeWindow();
    if (disposed) return;
    await track(
      listen("needResize", ({ payload }: Event<string>) => {
        if (!isMain.value) localPreference = payload !== "false";
        schedule("preference");
      }),
    );
    if (disposed) return;
    await track(listen<void>("text_scale_change", () => schedule("textScale")));
    if (disposed) return;
    const visible = await win.isVisible();
    if (disposed) return;
    if (!visible) {
      if (enabled()) await centerWindowOnCurrentMonitor();
      else await setWindowPos();
      if (!disposed) {
        await win.show();
        if (!isMain.value) {
          try {
            await win.setFocus();
          } catch (error) {
            await TGLogger.Warn(`[App][windowResize] 聚焦窗口失败：${String(error)}`).catch(
              console.error,
            );
          }
        }
      }
    }
    for (const method of <const>["onScaleChanged", "onMoved", "onResized"]) {
      if (disposed) return;
      try {
        await track(win[method](() => schedule("monitor")));
      } catch (error) {
        await TGLogger.Warn(`[App][${method}] 注册监听失败：${error}`);
      }
    }
    schedule("monitor");
  }

  return showAndWatch;
}
