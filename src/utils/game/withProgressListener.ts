/**
 * 游戏任务进度浮层
 * @since Beta v0.14.2
 */

import showLoading from "@comp/func/loading.js";
import { listen } from "@tauri-apps/api/event";

/**
 * 游戏任务进度事件及其载荷
 * @since Beta v0.14.2
 */
type ProgressEvents = {
  "game-cache://progress": TGApp.Game.Package.CacheClearProgress;
  "game-uninstall://progress": TGApp.Game.Installation.UninstallProgress;
  "game-install://abandon-progress": TGApp.Game.Package.InstallAbandonProgress;
};

/**
 * 仅在任务执行期间显示进度，任务结束时释放监听并关闭浮层。
 * @since Beta v0.14.2
 * @param options - 监听的事件、浮层标题、初始提示和进度前缀
 * @param run - 产生进度事件的任务
 * @returns 任务执行结果
 */
export async function withProgressListener<T>(
  options: { event: keyof ProgressEvents; title: string; subtitle: string; progressLabel?: string },
  run: () => Promise<T>,
): Promise<T> {
  const { event, title, subtitle, progressLabel = title } = options;
  let active = true;
  const unlisten = await listen<ProgressEvents[typeof event]>(event, ({ payload }) => {
    if (!active) return;
    const { completed, total } = payload;
    void showLoading.update(
      total > 0 ? `${progressLabel} ${completed}/${total}…` : `${progressLabel}…`,
    );
  });
  try {
    await showLoading.start(title, subtitle);
    return await run();
  } finally {
    active = false;
    const cleanup = await Promise.allSettled([Promise.resolve().then(unlisten), showLoading.end()]);
    for (const result of cleanup) {
      if (result.status === "rejected") {
        console.warn(`[${event}] 清理进度监听或浮层失败`, result.reason);
      }
    }
  }
}
