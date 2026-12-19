/**
 * 函数式组件的独立挂载与串行调用。
 * @since Beta v0.14.4
 */

import type { ComponentPublicInstance } from "vue";
import { createApp } from "vue";

/**
 * 创建按需挂载的组件入口，首次调用和后续调用共用同一个实例。
 * @since Beta v0.14.4
 * @param component - 提供函数式接口的组件
 * @param id - 独立挂载容器的 ID
 * @returns 获取组件公开实例的函数
 */
export function createFuncComponent<T extends ComponentPublicInstance>(
  component: new () => T,
  id: string,
): () => T {
  let instance: T | undefined;
  return () => {
    if (instance) return instance;
    const container = document.createElement("div");
    container.id = id;
    document.body.appendChild(container);
    instance = <T>createApp(component).mount(container);
    return instance;
  };
}

/**
 * 为需要等待用户操作的浮层创建独立队列，前一次失败后仍可继续。
 * @since Beta v0.14.4
 * @returns 按调用顺序执行异步任务的函数
 */
export function createOverlayQueue(): <T>(task: () => Promise<T>) => Promise<T> {
  let tail = Promise.resolve();
  return <T>(task: () => Promise<T>): Promise<T> => {
    const current = tail.then(task);
    tail = current.then(
      () => undefined,
      () => undefined,
    );
    return current;
  };
}
