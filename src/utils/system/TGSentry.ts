/**
 * Sentry 延迟初始化与早期错误缓存
 * @since Beta v0.14.3
 */

import type { FeedbackInternalOptions } from "@sentry/core";
import { invoke } from "@tauri-apps/api/core";
import { platform } from "@tauri-apps/plugin-os";
import type { App } from "vue";
import type { Router } from "vue-router";

/**
 * Sentry 初始化参数
 * @since Beta v0.14.2
 */
type SentryInitOptions = {
  app: App;
  buildTime?: string;
  commitHash?: string;
  environment?: string;
  release?: string;
  router: Router;
};

/**
 * Sentry 按需加载模块
 * @since Beta v0.14.2
 */
type SentryModule = typeof import("./TGSentryCompat.js");

const SENTRY_DSN =
  "https://8d59057c08ff381e1fccf3c9e97c6a6c@o4510617609175040.ingest.de.sentry.io/4510617659506768";
const EARLY_ERROR_LIMIT = 20;

const earlyErrors: Array<unknown> = [];
let sentryModule: SentryModule | undefined;
let readyResolve: (() => void) | undefined;
const ready = new Promise<void>((resolve) => {
  readyResolve = resolve;
});

/**
 * 缓存初始化前发生的错误
 * @since Beta v0.14.2
 * @param error - 错误对象
 * @returns 无返回值
 */
function pushEarlyError(error: unknown): void {
  if (earlyErrors.length < EARLY_ERROR_LIMIT) earlyErrors.push(error);
}

/**
 * 捕获初始化前的全局异常
 * @since Beta v0.14.2
 * @param event - 错误事件
 * @returns 无返回值
 */
function handleWindowError(event: ErrorEvent): void {
  pushEarlyError(event.error ?? event.message);
}

/**
 * 捕获初始化前的未处理 Promise 异常
 * @since Beta v0.14.2
 * @param event - Promise 拒绝事件
 * @returns 无返回值
 */
function handleUnhandledRejection(event: PromiseRejectionEvent): void {
  pushEarlyError(event.reason);
}

window.addEventListener("error", handleWindowError);
window.addEventListener("unhandledrejection", handleUnhandledRejection);

/**
 * 仅在 Windows 上检测 Microsoft Store 标识
 * @since Beta v0.14.3
 * @returns Windows 检测失败时返回 unknown，其他平台或平台未知时省略标签
 */
async function detectIsMsStore(): Promise<boolean | "unknown" | undefined> {
  try {
    if (platform() !== "windows") return undefined;
  } catch {
    return undefined;
  }
  try {
    return await invoke<boolean>("is_msix");
  } catch {
    return "unknown";
  }
}

/**
 * 在 Sentry 初始化前接管 Vue 错误处理并缓存错误
 * @since Beta v0.14.2
 * @param app - Vue 应用实例
 * @returns 无返回值
 */
export function installEarlyVueErrorHandler(app: App): void {
  app.config.errorHandler = (error) => {
    pushEarlyError(error);
    console.error(error);
  };
}

/**
 * 延迟初始化 Sentry，并将初始化前的错误补报
 * @since Beta v0.14.3
 * @param options - 初始化参数
 * @returns 无返回值
 */
export async function initSentry(options: SentryInitOptions): Promise<void> {
  try {
    const [Sentry, isMsStore] = await Promise.all([
      import("./TGSentryCompat.js"),
      detectIsMsStore(),
    ]);
    // 故意在 app.mount() 之后初始化，避免 Sentry 进入启动闭包。
    // @sentry/vue 的开发构建会提示 "Vue app is already mounted"，生产构建会剥离该提示；
    // Vue 错误仍会在此处挂到 app.config.errorHandler 上。
    Sentry.init({
      app: options.app,
      // 密码等输入值可能以 modelValue 等组件属性传递；不采集组件属性。
      attachProps: false,
      dsn: SENTRY_DSN,
      release: options.release,
      environment: options.environment,
      integrations: [
        Sentry.consoleLoggingIntegration({ levels: ["error"] }),
        Sentry.browserTracingIntegration({ router: options.router }),
      ],
      beforeSend(event) {
        if (event.exception && event.event_id) {
          Sentry.showReportDialog({ eventId: event.event_id });
        }
        return event;
      },
    });
    sentryModule = Sentry;
    window.removeEventListener("error", handleWindowError);
    window.removeEventListener("unhandledrejection", handleUnhandledRejection);
    if (isMsStore !== undefined) Sentry.setTag("isMsStore", String(isMsStore));
    if (options.commitHash !== undefined) Sentry.setTag("commitHash", options.commitHash);
    if (options.buildTime !== undefined) Sentry.setTag("buildTime", options.buildTime);
    for (const error of earlyErrors.splice(0)) Sentry.captureException(error);
  } catch (error) {
    console.error(error);
  } finally {
    readyResolve?.();
  }
}

/**
 * 等待 Sentry 初始化完成并获取模块
 * @since Beta v0.14.2
 * @returns Sentry 模块
 */
async function getSentry(): Promise<SentryModule | undefined> {
  await ready;
  return sentryModule;
}

/**
 * 添加 Sentry 反馈集成
 * @since Beta v0.14.2
 * @param options - 反馈表单配置
 * @returns 无返回值
 */
export async function addSentryFeedbackIntegration(
  options: FeedbackInternalOptions,
): Promise<void> {
  const Sentry = await getSentry();
  if (Sentry === undefined) return;
  Sentry.addIntegration(Sentry.feedbackAsyncIntegration(options));
}

/**
 * 设置 Sentry 用户
 * @since Beta v0.14.2
 * @param user - 用户信息
 * @returns 无返回值
 */
export async function reportSentryUser(user: { id: string }): Promise<void> {
  const Sentry = await getSentry();
  if (Sentry === undefined) return;
  Sentry.setUser(user);
}

/**
 * 记录 Sentry 信息日志
 * @since Beta v0.14.2
 * @param message - 日志内容
 * @returns 无返回值
 */
export async function logSentryInfo(message: string): Promise<void> {
  const Sentry = await getSentry();
  if (Sentry === undefined) return;
  Sentry.logger.info(message);
}
