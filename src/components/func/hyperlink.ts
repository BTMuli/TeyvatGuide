/**
 * hyperlink 组件封装，函数式调用
 * @since Beta v0.14.4
 */

import { createFuncComponent } from "./func-component.js";
import HyperLink from "./hyperlink.vue";

const getHyperLink = createFuncComponent(HyperLink, "tg-func-hyperlink");

export type HyperLinkParams = {
  /** id */
  id: string;
  /** 名称 */
  name: string;
  /**
   * 描述
   * @remarks htmlText
   */
  desc: string;
};

/**
 * 显示超链接详情。
 * @since Beta v0.14.4
 * @param info - 当前超链接信息
 * @returns 弹层显示任务
 */
async function showHyperLink(info: HyperLinkParams): Promise<void> {
  await getHyperLink().displayBox(info);
}

export default showHyperLink;
