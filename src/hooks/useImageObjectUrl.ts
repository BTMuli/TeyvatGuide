/**
 * 图片 Blob URL 生命周期控制
 * @since Beta v0.14.2
 */
import { onUnmounted, ref, type Ref } from "vue";

import { saveImgBlob } from "@/utils/share/TGShare.js";

/**
 * 图片对象 URL 控制器
 * @since Beta v0.14.2
 */
type ImageObjectUrlController = {
  url: Ref<string | undefined>;
  load: (source: string) => Promise<void>;
  set: (source: string | undefined) => void;
  clear: () => void;
};

/**
 * 管理图片请求生成的 Blob URL，并回收已失效的请求结果。
 * @since Beta v0.14.2
 * @returns 图片 URL 与加载控制器
 */
export default function useImageObjectUrl(): ImageObjectUrlController {
  const url = ref<string>();
  let ownedUrl: string | undefined;
  let requestGeneration: number = 0;
  let alive: boolean = true;

  onUnmounted(dispose);

  /**
   * 加载图片并只接受当前请求的结果。
   * @since Beta v0.14.2
   * @param source - 图片来源
   * @returns 无返回值
   */
  async function load(source: string): Promise<void> {
    if (!alive) return;
    const generation = ++requestGeneration;
    setCurrentUrl(undefined, false);
    const result = await saveImgBlob(source);
    const ownsResult = isBlobUrl(result) && result !== source;
    if (!alive || generation !== requestGeneration) {
      if (ownsResult) URL.revokeObjectURL(result);
      return;
    }
    setCurrentUrl(result, ownsResult);
  }

  /**
   * 设置不由当前控制器创建的图片来源。
   * @since Beta v0.14.2
   * @param source - 图片来源
   */
  function set(source: string | undefined): void {
    requestGeneration += 1;
    if (url.value === source) return;
    revokeOwnedUrl();
    url.value = source;
  }

  /**
   * 清空当前图片来源并使未完成请求失效。
   * @since Beta v0.14.2
   */
  function clear(): void {
    requestGeneration += 1;
    if (url.value === undefined && ownedUrl === undefined) return;
    revokeOwnedUrl();
    url.value = undefined;
  }

  /**
   * 写入当前请求产生的图片来源。
   * @since Beta v0.14.2
   * @param value - 图片来源
   * @param owns - 是否由当前控制器创建
   */
  function setCurrentUrl(value: string | undefined, owns: boolean): void {
    if (url.value === value) return;
    revokeOwnedUrl();
    if (owns && value !== undefined && isBlobUrl(value)) ownedUrl = value;
    url.value = value;
  }

  /**
   * 释放当前控制器创建的图片对象 URL。
   * @since Beta v0.14.2
   */
  function revokeOwnedUrl(): void {
    if (ownedUrl === undefined) return;
    URL.revokeObjectURL(ownedUrl);
    ownedUrl = undefined;
  }

  /**
   * 组件卸载时失效请求并释放自有对象 URL。
   * @since Beta v0.14.2
   */
  function dispose(): void {
    if (!alive) return;
    alive = false;
    requestGeneration += 1;
    revokeOwnedUrl();
    url.value = undefined;
  }

  /**
   * 判断字符串是否为 Blob URL。
   * @since Beta v0.14.2
   * @param value - 图片来源
   * @returns 是否为 Blob URL
   */
  function isBlobUrl(value: string): boolean {
    return value.startsWith("blob:");
  }

  return { url, load, set, clear };
}
