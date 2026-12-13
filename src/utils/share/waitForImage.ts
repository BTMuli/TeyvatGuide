/**
 * 分享截图前的图片加载等待
 * @since Beta v0.14.2
 */

/**
 * 等待封面完成加载，加载失败或超过 8 秒时继续分享。
 * @since Beta v0.14.2
 * @param image - 封面图片元素
 * @returns 等待结束
 */
export function waitForImage(image: HTMLImageElement | null | undefined): Promise<void> {
  if (!image || image.complete) return Promise.resolve();
  return new Promise<void>((resolve) => {
    let timeout = 0;
    const finish = (): void => {
      image.removeEventListener("load", finish);
      image.removeEventListener("error", finish);
      window.clearTimeout(timeout);
      resolve();
    };
    timeout = window.setTimeout(finish, 8000);
    image.addEventListener("load", finish);
    image.addEventListener("error", finish);
  });
}
