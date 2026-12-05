/**
 * 帖子图片批量下载工具。
 * @since Beta v0.14.2
 */

import { join } from "@tauri-apps/api/path";
import { mkdir, writeFile } from "@tauri-apps/plugin-fs";

import TGHttps from "../network/TGHttps.js";
import TGLogger from "../system/TGLogger.js";

/** 帖子图片下载进度回调。 @since Beta v0.14.2 */
type PostImageDownloadProgress = (completed: number, total: number, succeeded: number) => void;

/** 帖子图片批量下载结果。 @since Beta v0.14.2 */
type PostImageDownloadResult = {
  /** 图片目录 */
  directory: string;
  /** 成功保存的图片数量 */
  succeeded: number;
  /** 下载或保存失败的图片数量 */
  failed: number;
};

/** 支持保存的图片后缀。 @since Beta v0.14.2 */
type ImageExtension = "jpg" | "png" | "gif" | "webp" | "bmp" | "tiff" | "avif" | "heic" | "svg";

const IMAGE_EXTENSIONS: ReadonlySet<ImageExtension> = new Set([
  "jpg",
  "png",
  "gif",
  "webp",
  "bmp",
  "tiff",
  "avif",
  "heic",
  "svg",
]);

const MAX_DIRECTORY_PART_LENGTH = 80;
const MAX_CONCURRENT_DOWNLOADS = 3;

/**
 * 清理帖子目录名中的平台相关非法字符。
 * @since Beta v0.14.2
 * @param value - 原始目录名片段
 * @param fallback - 片段为空时使用的默认值
 * @returns 可用于目录名的片段
 */
function sanitizeDirectoryPart(value: string, fallback: string = ""): string {
  const normalized = Array.from(value.replace(/[<>:"/\\|?*]/gu, "_").replace(/\s+/gu, "_"))
    .map((char) => (char.charCodeAt(0) < 32 ? "_" : char))
    .slice(0, MAX_DIRECTORY_PART_LENGTH);
  return normalized.join("").replace(/[. ]+$/u, "") || fallback;
}

/**
 * 创建帖子图片保存的唯一目录名。
 * @since Beta v0.14.2
 * @param postId - 帖子 ID
 * @returns 新目录名
 */
function createDirectoryName(postId: string): string {
  const idPart = sanitizeDirectoryPart(postId, "unknown");
  return `PostSave_${idPart}_${crypto.randomUUID()}`;
}

/**
 * 判断字节序列是否以指定标记开头。
 * @since Beta v0.14.2
 * @param bytes - 图片字节
 * @param signature - 文件标记
 * @param offset - 起始偏移量
 * @returns 是否匹配
 */
function startsWithSignature(
  bytes: Uint8Array,
  signature: ReadonlyArray<number>,
  offset: number = 0,
): boolean {
  if (bytes.length < offset + signature.length) return false;
  return signature.every((value, index) => bytes[offset + index] === value);
}

/**
 * 读取 URL 中可信的图片后缀。
 * @since Beta v0.14.2
 * @param source - 图片 URL
 * @returns 规范化的图片后缀
 */
function getUrlImageExtension(source: string): ImageExtension | undefined {
  if (!URL.canParse(source)) return undefined;
  const pathname = new URL(source).pathname;
  const filename = pathname.slice(pathname.lastIndexOf("/") + 1);
  const match = /\.([a-z0-9]{2,5})$/iu.exec(filename);
  if (!match) return undefined;
  const extension = match[1].toLowerCase();
  if (extension === "jpeg") return "jpg";
  if (extension === "tif") return "tiff";
  if (extension === "heif") return "heic";
  return IMAGE_EXTENSIONS.has(<ImageExtension>extension) ? <ImageExtension>extension : undefined;
}

/**
 * 判断响应是否明显是 HTML 或 XML 错误页。
 * @since Beta v0.14.2
 * @param bytes - 响应字节
 * @returns 是否为标记文本
 */
function isMarkupResponse(bytes: Uint8Array): boolean {
  const prefix = new TextDecoder()
    .decode(bytes.subarray(0, 512))
    .replace(/^\uFEFF/u, "")
    .trimStart()
    .toLowerCase();
  return prefix.startsWith("<") && prefix.includes(">");
}

/**
 * 根据文件内容和 URL 确定图片后缀。
 * @since Beta v0.14.2
 * @param bytes - 图片字节
 * @param source - 原始图片 URL
 * @returns 图片后缀；无法识别时返回 undefined
 */
function detectImageExtension(bytes: Uint8Array, source: string): ImageExtension | undefined {
  if (startsWithSignature(bytes, [0xff, 0xd8, 0xff])) return "jpg";
  if (startsWithSignature(bytes, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return "png";
  if (startsWithSignature(bytes, [0x47, 0x49, 0x46, 0x38])) return "gif";
  if (
    startsWithSignature(bytes, [0x52, 0x49, 0x46, 0x46]) &&
    startsWithSignature(bytes, [0x57, 0x45, 0x42, 0x50], 8)
  ) {
    return "webp";
  }
  if (startsWithSignature(bytes, [0x42, 0x4d])) return "bmp";
  if (
    startsWithSignature(bytes, [0x49, 0x49, 0x2a, 0x00]) ||
    startsWithSignature(bytes, [0x4d, 0x4d, 0x00, 0x2a])
  ) {
    return "tiff";
  }
  if (startsWithSignature(bytes, [0x66, 0x74, 0x79, 0x70], 4)) {
    const brand = new TextDecoder().decode(bytes.subarray(8, 12)).toLowerCase();
    if (brand === "avif" || brand === "avis") return "avif";
    if (brand === "heic" || brand === "heix" || brand === "hevc" || brand === "hevx") {
      return "heic";
    }
  }
  const textPrefix = new TextDecoder()
    .decode(bytes.subarray(0, 512))
    .replace(/^\uFEFF/u, "")
    .trimStart()
    .toLowerCase();
  if (
    textPrefix.startsWith("<svg") ||
    (textPrefix.startsWith("<?xml") && textPrefix.includes("<svg"))
  ) {
    return "svg";
  }
  if (isMarkupResponse(bytes)) return undefined;
  return getUrlImageExtension(source);
}

/**
 * 记录单张图片失败，日志异常不影响批量结果。
 * @since Beta v0.14.2
 * @param source - 图片 URL
 * @param cause - 失败原因
 * @returns 无返回值
 */
async function logImageFailure(source: string, cause: unknown): Promise<void> {
  try {
    await TGLogger.Error(`[postImageDownload] 图片下载失败：${source}；${String(cause)}`);
  } catch (logError) {
    console.error(`[postImageDownload] 写入失败日志异常：${String(logError)}`, cause);
  }
}

/**
 * 安全地同步通知下载进度。
 * @since Beta v0.14.2
 * @param callback - 进度回调
 * @param completed - 已完成数量
 * @param total - 总数量
 * @param succeeded - 已成功保存数量
 * @returns 无返回值
 */
function reportProgress(
  callback: PostImageDownloadProgress | undefined,
  completed: number,
  total: number,
  succeeded: number,
): void {
  if (callback === undefined) return;
  try {
    callback(completed, total, succeeded);
  } catch (error) {
    void logImageFailure("progress-callback", error);
  }
}

/**
 * 下载并保存单张图片。
 * @since Beta v0.14.2
 * @param source - 图片 URL
 * @param index - 图片在帖子中的顺序
 * @param directory - 目标目录
 * @returns 是否保存成功
 */
async function downloadOneImage(
  source: string,
  index: number,
  directory: string,
): Promise<boolean> {
  const fileNumber = String(index + 1).padStart(3, "0");
  try {
    const bytes = new Uint8Array(await TGHttps.buffer(source));
    if (bytes.byteLength === 0) throw new Error("图片内容为空");
    const extension = detectImageExtension(bytes, source);
    if (extension === undefined) throw new Error("图片格式无法识别或响应不是图片");
    const filePath = await join(directory, `${fileNumber}.${extension}`);
    await writeFile(filePath, bytes, { createNew: true });
    return true;
  } catch (error) {
    await logImageFailure(source, error);
    return false;
  }
}

/**
 * 创建帖子图片下载目录。
 * @since Beta v0.14.2
 * @param parentDirectory - 用户选择的父目录
 * @param postId - 帖子 ID
 * @returns 新建的图片目录路径
 */
export async function createPostImageDownloadDirectory(
  parentDirectory: string,
  postId: string,
): Promise<string> {
  if (!parentDirectory.trim()) throw new TypeError("图片下载父目录不能为空");
  const directory = await join(parentDirectory, createDirectoryName(postId));
  await mkdir(directory);
  return directory;
}

/**
 * 批量下载帖子图片到指定目录。
 * @since Beta v0.14.2
 * @param urls - 按帖子顺序排列的图片 URL
 * @param directory - 已创建的图片目录
 * @param onProgress - 每张图片结束时同步调用的进度回调
 * @returns 目标目录路径和成功、失败数量
 */
export async function downloadPostImages(
  urls: ReadonlyArray<string>,
  directory: string,
  onProgress?: PostImageDownloadProgress,
): Promise<PostImageDownloadResult> {
  if (!directory.trim()) throw new TypeError("图片下载目录不能为空");

  let nextIndex = 0;
  let completed = 0;
  let succeeded = 0;
  const worker = async (): Promise<void> => {
    while (true) {
      const index = nextIndex++;
      if (index >= urls.length) return;
      const success = await downloadOneImage(urls[index], index, directory);
      if (success) succeeded += 1;
      completed += 1;
      reportProgress(onProgress, completed, urls.length, succeeded);
    }
  };
  const workerCount = Math.min(MAX_CONCURRENT_DOWNLOADS, urls.length);
  await Promise.all(Array.from({ length: workerCount }, () => worker()));
  return { directory, succeeded, failed: urls.length - succeeded };
}
