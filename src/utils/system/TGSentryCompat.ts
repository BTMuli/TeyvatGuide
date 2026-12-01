/**
 * Sentry 子集导出，供延迟加载时保留 tree-shaking
 * @since Beta v0.14.2
 */

export {
  addIntegration,
  browserTracingIntegration,
  captureException,
  consoleLoggingIntegration,
  feedbackAsyncIntegration,
  init,
  logger,
  setTag,
  setUser,
  showReportDialog,
} from "@sentry/vue";
