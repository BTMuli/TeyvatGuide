/**
 * snackbar 组件封装，函数式调用
 * @since Beta v0.14.4
 */

import { createFuncComponent } from "./func-component.js";
import Snackbar from "./snackbar.vue";

const getSnackbar = createFuncComponent(Snackbar, "tg-func-snackbar");

export type SnackbarParams = { text: string; color: string; timeout: number };

/**
 * 显示消息并重新计算自动关闭时间。
 * @since Beta v0.14.4
 * @param text - 消息正文
 * @param color - 消息类型或颜色
 * @param timeout - 显示时长（毫秒）
 */
function showSnackbarFull(text: string, color = "success", timeout = 1500): void {
  getSnackbar().displayBox({ text, color, timeout });
}

function showSnackbarCancel(text: string, timeout?: number): void {
  showSnackbarFull(text, "cancel", timeout);
}

function showSnackbarError(text: string, timeout?: number): void {
  showSnackbarFull(text, "error", timeout);
}

function showSnackbarInfo(text: string, timeout?: number): void {
  showSnackbarFull(text, "info", timeout);
}

function showSnackbarSuccess(text: string, timeout?: number): void {
  showSnackbarFull(text, "success", timeout);
}

function showSnackbarWarn(text: string, timeout?: number): void {
  showSnackbarFull(text, "warn", timeout);
}

const showSnackbar = {
  _: showSnackbarFull,
  cancel: showSnackbarCancel,
  error: showSnackbarError,
  info: showSnackbarInfo,
  success: showSnackbarSuccess,
  warn: showSnackbarWarn,
};
export default showSnackbar;
