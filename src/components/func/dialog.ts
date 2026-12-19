/**
 * dialog 组件封装，函数式调用
 * @since Beta v0.14.4
 */

import Dialog from "./dialog.vue";
import { createFuncComponent, createOverlayQueue } from "./func-component.js";

const getDialog = createFuncComponent(Dialog, "tg-func-dialog");
const enqueueDialog = createOverlayQueue();

export type DialogParams = DialogCheckParams | DialogInputParams;
/** 基础弹窗参数 */
type DialogBaseParams = {
  /** 标题 */
  title: string;
  /** 文本 */
  text?: string;
  /** 点击外部取消 */
  otcancel?: boolean;
  /** 确认label */
  confirmLabel?: string;
  /** 取消label */
  cancelLabel?: string;
};
/** 确认弹窗 */
export type DialogCheckParams = DialogBaseParams & {
  /** 模式：确认 */
  mode: "check";
};
/** 输入弹窗 */
export type DialogInputParams = DialogBaseParams & {
  /** 模式：输入 */
  mode: "input";
  /** 默认值 */
  input?: string;
  /** 输入类型 */
  type?: string;
};

/**
 * 排队调用完整弹窗封装。
 * @since Beta v0.14.4
 * @param mode - 弹窗模式
 * @param title - 标题
 * @param text - 文本
 * @param input - 默认输入值
 * @param otcancel - 是否允许点击外部取消
 * @returns 弹窗结果
 */
function queuedDialogFull(
  mode: "check" | "input",
  title: string,
  text?: string,
  input?: string,
  otcancel?: boolean,
): Promise<boolean | string | undefined> {
  if (mode === "check") return queuedDialogCheck(title, text, otcancel);
  return queuedDialogInput(title, text, input, otcancel);
}

/**
 * 排队调用确认弹窗简易封装。
 * @since Beta v0.14.4
 * @param title - 标题
 * @param text - 文本
 * @param otcancel - 是否允许点击外部取消
 * @returns 确认结果
 */
function queuedDialogCheck(
  title: string,
  text?: string,
  otcancel?: boolean,
): Promise<boolean | undefined> {
  return queuedDialogCheckFull({ title, text, otcancel });
}

/**
 * 排队调用输入弹窗简易封装。
 * @since Beta v0.14.4
 * @param title - 标题
 * @param text - 文本
 * @param input - 默认输入值
 * @param otcancel - 是否允许点击外部取消
 * @returns 输入结果
 */
function queuedDialogInput(
  title: string,
  text?: string,
  input?: string,
  otcancel?: boolean,
): Promise<string | false | undefined> {
  return queuedDialogInputFull({ title, text, input, otcancel });
}

/**
 * 排队调用输入弹窗完整封装。
 * @since Beta v0.14.4
 * @param opts - 弹窗参数
 * @returns 输入结果
 */
function queuedDialogInputFull(
  opts: Omit<DialogInputParams, "mode">,
): Promise<string | false | undefined> {
  return enqueueDialog(async () => {
    const { confirmed, input } = await getDialog().displayBox({ ...opts, mode: "input" });
    return confirmed === true ? input : confirmed;
  });
}

/**
 * 排队调用确认弹窗完整封装。
 * @since Beta v0.14.4
 * @param opts - 弹窗参数
 * @returns 确认结果
 */
function queuedDialogCheckFull(opts: DialogBaseParams): Promise<boolean | undefined> {
  return enqueueDialog(async () => {
    const { confirmed } = await getDialog().displayBox({ ...opts, mode: "check" });
    return confirmed;
  });
}

const showDialog = {
  _: queuedDialogFull,
  check: queuedDialogCheck,
  input: queuedDialogInput,
  inputF: queuedDialogInputFull,
  checkF: queuedDialogCheckFull,
};

export default showDialog;
