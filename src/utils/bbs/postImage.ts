/**
 * 米游社帖子图片地址处理。
 * @since Beta v0.14.2
 */

/**
 * 获取帖子原图地址，保留图片处理以外的查询参数。
 * @since Beta v0.13.2
 * @param source - 帖子的图片地址
 * @returns 可预览的原图地址
 */
export function getPostImageOriginalUrl(source: string): URL | undefined {
  if (!URL.canParse(source)) return undefined;
  const url = new URL(source);
  if (url.protocol !== "https:" && url.protocol !== "http:") return undefined;
  url.searchParams.delete("x-oss-process");
  return url;
}

/**
 * 获取图片的显示格式，优先读取显式转码参数。
 * @since Beta v0.14.2
 * @param source - 图片地址
 * @returns 图片显示格式
 */
export function getPostImageDisplayFormat(source: string): string {
  if (!URL.canParse(source)) return "png";
  const url = new URL(source);
  const converted = url.searchParams.get("x-oss-process")?.match(/\/format,([a-z0-9]+)/i)?.[1];
  return (
    converted?.toLowerCase() ?? url.pathname.match(/\.([a-z0-9]+)$/i)?.[1].toLowerCase() ?? "png"
  );
}

/**
 * 获取全尺寸显示地址，显式转码米游社静态图片，兼容后缀伪装为 PNG 的 HEIC。
 * @since Beta v0.14.2
 * @param source - 图片原地址
 * @returns 可显示的全尺寸图片地址；GIF 保留动画，其他来源不转码
 */
export function getPostImageDisplayUrl(source: string): URL | undefined {
  const url = getPostImageOriginalUrl(source);
  if (!url) return undefined;
  if (url.hostname !== "upload-bbs.miyoushe.com" && url.hostname !== "upload-bbs.mihoyo.com") {
    return url;
  }
  const format = getPostImageDisplayFormat(url.href);
  if (format === "gif") return url;
  const outputFormat =
    format === "jpeg" ? "jpg" : ["jpg", "png", "webp"].includes(format) ? format : "png";
  url.searchParams.set("x-oss-process", `image/format,${outputFormat}`);
  return url;
}

/**
 * 按布局尺寸请求可显示的米游社图片缩略图，保留比例与 GIF 动画。
 * @since Beta v0.14.2
 * @param source - 帖子的图片地址
 * @param size - 布局中的目标宽度或高度
 * @param quality - 有损图片的目标质量
 * @param dimension - 用于缩放的尺寸方向
 * @returns 缩略图地址
 */
export function getPostImageThumbnailUrl(
  source: string,
  size: number,
  quality: number,
  dimension: "width" | "height" = "width",
): string {
  if (!Number.isFinite(size) || size <= 0) return source;
  const url = getPostImageDisplayUrl(source);
  if (
    !url ||
    (url.hostname !== "upload-bbs.miyoushe.com" && url.hostname !== "upload-bbs.mihoyo.com")
  ) {
    return source;
  }
  const fitSize = Math.min(16384, Math.ceil(size));
  const axis = dimension === "height" ? "h" : "w";
  const format = getPostImageDisplayFormat(url.href);
  const formatStep = format === "gif" ? "" : `/format,${format}`;
  const qualityStep =
    ["jpg", "jpeg", "webp"].includes(format) && quality >= 1 && quality < 100
      ? `/quality,Q_${Math.round(quality)}`
      : "";
  url.searchParams.set(
    "x-oss-process",
    `image/resize,${axis}_${fitSize}${formatStep}${qualityStep}`,
  );
  return url.href;
}

/**
 * 按帖子正文顺序收集可下载的原图地址。
 * @since Beta v0.14.2
 * @param nodes - 已渲染的帖子结构化节点
 * @param images - 帖子接口返回的图片列表，用于补齐未出现在渲染节点中的图片
 * @returns 去重后的原图地址
 */
export function getPostImageDownloadUrls(
  nodes: ReadonlyArray<TGApp.BBS.SctPost.Base>,
  images: ReadonlyArray<TGApp.BBS.Post.Image> = [],
): Array<string> {
  /** 用于提取图片和折叠字段的结构化插入值。 @since Beta v0.14.2 */
  type DownloadInsert = {
    image?: string | TGApp.BBS.Post.Image;
    fold?: TGApp.BBS.PostEdit.Fold;
  };

  const urls: Array<string> = [];
  const seen = new Set<string>();

  /**
   * 添加规范化后的图片地址。
   * @since Beta v0.14.2
   * @param source - 图片地址
   */
  function appendUrl(source: string): void {
    const originalUrl = getPostImageOriginalUrl(source);
    if (!originalUrl) return;
    originalUrl.hash = "";
    const normalizedUrl = originalUrl.href;
    if (seen.has(normalizedUrl)) return;
    seen.add(normalizedUrl);
    urls.push(normalizedUrl);
  }

  /**
   * 递归收集帖子结构化节点中的图片地址。
   * @since Beta v0.14.2
   * @param values - 帖子结构化节点
   */
  function collectNodes(values: ReadonlyArray<TGApp.BBS.SctPost.Base>): void {
    for (const node of values) {
      if (typeof node.insert !== "string") {
        const insert = <DownloadInsert>node.insert;
        const image = insert.image;
        if (image !== undefined) appendUrl(typeof image === "string" ? image : image.url);

        const fold = insert.fold;
        if (fold !== undefined) {
          try {
            const titleNodes = <Array<TGApp.BBS.SctPost.Base>>JSON.parse(fold.title);
            const contentNodes = <Array<TGApp.BBS.SctPost.Base>>JSON.parse(fold.content);
            if (Array.isArray(titleNodes) && Array.isArray(contentNodes)) {
              collectNodes(titleNodes);
              collectNodes(contentNodes);
            }
          } catch {
            // 损坏的折叠内容不影响帖子其他节点和 image_list 的下载。
          }
        }
      }

      const children = node.children;
      if (children) collectNodes(children);
    }
  }

  collectNodes(nodes);
  for (const image of images) appendUrl(image.url);
  return urls;
}
