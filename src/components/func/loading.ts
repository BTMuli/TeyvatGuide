/**
 * loading 组件封装，函数式调用
 * @since Beta v0.14.4
 */

import { createFuncComponent } from "./func-component.js";
import Loading from "./loading.vue";

const getLoading = createFuncComponent(Loading, "tg-func-loading");

export type LoadingParams = { show: boolean; title?: string; subtitle?: string; empty?: boolean };
type LoadingUpdateParams = Omit<LoadingParams, "show" | "subtitle"> & { timeout?: number };
// 低于100则不可感，高于200则过于缓慢
const TIMEOUT: Readonly<number> = 150;

/**
 * 更新加载浮层，关闭时等待退场或重新打开。
 * @since Beta v0.14.4
 * @param option - 显示状态和加载内容
 * @returns 本次状态更新任务
 */
async function showLoadingFull(option: LoadingParams): Promise<void> {
  await getLoading().displayBox(option);
}

async function showLoadingStart(
  title: string,
  subtitle?: string,
  timeout: number = TIMEOUT,
): Promise<void> {
  await showLoadingFull({ show: true, title, subtitle, empty: false });
  await new Promise<void>((resolve) => setTimeout(resolve, timeout));
}

async function showLoadingUpdate(subtitle: string, opt?: LoadingUpdateParams): Promise<void> {
  await showLoadingFull({ show: true, title: opt?.title, subtitle, empty: opt?.empty });
  await new Promise<void>((resolve) => setTimeout(resolve, opt?.timeout ?? TIMEOUT));
}

async function showLoadingEmpty(title: string, subtitle?: string): Promise<void> {
  await showLoadingFull({ show: true, title, subtitle, empty: true });
}

async function showLoadingEnd(): Promise<void> {
  await showLoadingFull({ show: false });
}

/**
 * 将一次分享截图的阶段进度显示在加载浮层中
 * @since Beta v0.13.2
 * @returns 独立的分享进度回调
 */
function createShareProgressReporter(): TGApp.App.Share.ProgressCallback {
  let lastPhase: TGApp.App.Share.Progress["phase"] | undefined;
  let lastUpdateAt = 0;

  return ({ phase, current, total }) => {
    const now = performance.now();
    if (phase === lastPhase && current < total && now - lastUpdateAt < 80) return;
    lastPhase = phase;
    lastUpdateAt = now;

    const title = phase === "capture" ? "正在生成图片" : "正在烘焙毛玻璃";
    const progressText = total > 0 ? `${current}/${total}` : "正在渲染截图";
    const subtitle = phase === "snapshot" ? "正在截取背景" : progressText;
    void showLoadingUpdate(subtitle, { title, timeout: 0 });
  };
}

const showLoading = {
  _: showLoadingFull,
  start: showLoadingStart,
  update: showLoadingUpdate,
  share: createShareProgressReporter,
  empty: showLoadingEmpty,
  end: showLoadingEnd,
};

export default showLoading;
