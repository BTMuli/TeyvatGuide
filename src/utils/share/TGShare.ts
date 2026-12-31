/**
 * 生成分享截图并保存到本地
 * @since Beta v0.14.4
 */

import type { Options } from "@btmuli/html2canvas";
import showSnackbar from "@comp/func/snackbar.js";
import mdiWoff2Url from "@mdi/font/fonts/materialdesignicons-webfont.woff2?url";
import useAppStore from "@store/app.js";
import { path } from "@tauri-apps/api";
import { sep } from "@tauri-apps/api/path";
import { writeImage } from "@tauri-apps/plugin-clipboard-manager";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import { platform } from "@tauri-apps/plugin-os";
import type { Options as ModernScreenshotOptions } from "modern-screenshot";
import workerUrl from "modern-screenshot/worker?url&no-inline";
import { storeToRefs } from "pinia";

import { formatByteSize } from "../display/fmtLite.js";
import TGHttps from "../network/TGHttps.js";
import TGLogger from "../system/TGLogger.js";

import {
  drawShareBackdropBlur,
  type ShareBackdropBlurBatchRequest,
  type ShareBackdropBlurBatchResponse,
  type ShareBackdropBlurRequest,
} from "./backdropBlur.js";
import ShareBackdropWorker from "./backdropWorker?worker";

import fontGenshinLightUrl from "@/assets/fonts/HYWenHei-55W.ttf?url";
import fontJetbrainsBoldUrl from "@/assets/fonts/JetBrainsMono-Bold.ttf?url";
import fontJetbrainsUrl from "@/assets/fonts/JetBrainsMono-Regular.ttf?url";
import fontGenshinUrl from "@/assets/fonts/zh-cn.ttf?url";

let modernScreenshotLoader: Promise<typeof import("modern-screenshot")> | undefined;

/**
 * 按需加载 modern-screenshot，避免截图依赖进入页面初始包
 * @since Beta v0.14.2
 * @returns modern-screenshot 模块
 */
function loadModernScreenshot(): Promise<typeof import("modern-screenshot")> {
  modernScreenshotLoader ??= import("modern-screenshot");
  return modernScreenshotLoader;
}

/**
 * 保存图片-canvas
 * @since Beta v0.13.0
 * @param buffer - 图片数据
 * @param filename - 文件名，可不带扩展名或已包含目标扩展名
 * @param format - 文件格式
 * @param filterName - 保存对话框的筛选器名称
 * @returns 无返回值
 */
export async function saveBufferFile(
  buffer: ArrayBuffer,
  filename: string,
  format?: string,
  filterName?: string,
): Promise<void> {
  if (format === undefined) format = "png";
  const extension = `.${format}`;
  const defaultFilename = filename.toLowerCase().endsWith(extension.toLowerCase())
    ? filename
    : `${filename}${extension}`;
  const name = filterName ?? "图片";
  const res = await save({
    title: `保存${name}`,
    filters: [{ name, extensions: [format] }],
    defaultPath: `${await path.downloadDir()}${path.sep()}${defaultFilename}`,
  });
  if (res === null) {
    await TGLogger.Info(`[saveCanvasImg][${filename}] 未选择保存路径`);
    showSnackbar.cancel("未选择保存路径");
    return;
  }
  const bf = new Uint8Array(buffer);
  await writeFile(res, bf);
  const realName = res.split(sep()).pop();
  await TGLogger.Info(`[saveCanvasImg][${realName}] 已将图像保存到本地`);
  showSnackbar.success(`已将 ${realName} 保存到本地，大小为 ${formatByteSize(bf.length)}`);
}

/**
 * 从远程获取buffer并保存到本地文件
 * @since Beta v0.10.0
 * @param url - 图片链接
 * @param fn - 文件名
 * @returns 保存结果
 */
export async function saveImgFile(url: string, fn: string, fmt?: string): Promise<void> {
  let buffer: ArrayBuffer | undefined;
  try {
    buffer = await TGHttps.buffer(url);
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取图像Buffer失败：${errMsg}`);
    await TGLogger.Error(`[TGShare][saveImgFile] 获取图像Buffer失败：${url}`);
    await TGLogger.Error(`${e}`);
    return;
  }
  if (buffer === undefined) return;
  await saveBufferFile(buffer, fn, fmt);
}

/**
 * 将图片保存到本地
 * @since Beta v0.10.0
 * @todo format param
 * @param url - 图片链接
 * @returns 图片元素
 */
export async function saveImgBlob(url: string): Promise<string> {
  let buffer: ArrayBuffer | undefined;
  try {
    buffer = await TGHttps.buffer(url);
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await TGLogger.Error(`[TGShare][saveImgBlob] 获取图像Buffer失败: ${url}`);
    await TGLogger.Error(`[TGShare][saveImgBlob] ${errMsg}`);
    return url;
  }
  const blob = new Blob([new Uint8Array(buffer)], { type: "image/png" });
  return URL.createObjectURL(blob);
}

/**
 * 获取分享截图背景色
 * @since Beta v0.9.0
 * @returns 背景色
 */
function getShareImgBgColor(): string {
  let theme = localStorage.getItem("theme");
  if (theme) theme = JSON.parse(theme).theme;
  if (theme === "dark") return "#1e1e1e";
  return "#ffffff";
}

/**
 * 获取 modern-screenshot 截图根节点背景色
 *
 * modern-screenshot 会用 backgroundColor 覆盖克隆根节点自身的 background-color；
 * 根节点已有底色时应保留，仅在透明时使用页面底色兜底。
 * @since Beta v0.12.0
 * @param element - 截图根节点
 * @returns 截图根节点背景色
 */
function getShareRootBgColor(element: HTMLElement): string {
  const backgroundColor = getComputedStyle(element).backgroundColor;
  if (
    backgroundColor === "" ||
    backgroundColor === "transparent" ||
    backgroundColor === "rgba(0, 0, 0, 0)"
  ) {
    return getShareImgBgColor();
  }
  return backgroundColor;
}

/**
 * 过滤分享图中需忽略的节点（兼容 data-html2canvas-ignore）
 * @since Beta v0.12.0
 * @param node - DOM 节点
 * @returns 是否纳入截图
 */
function shareIgnoreFilter(node: Node): boolean {
  if (!(node instanceof Element)) return true;
  return !node.hasAttribute("data-html2canvas-ignore");
}

/**
 * 短暂等待异步图片占位替换为 img，避免在图片挂载前克隆分享内容。
 * @since Beta v0.13.2
 * @param root - 截图根节点
 */
function waitForShareImages(root: HTMLElement): Promise<void> {
  const pending = "[data-tg-share-image-pending]";
  if (root.querySelector(pending) === null) return Promise.resolve();
  return new Promise((resolve) => {
    const observer = new MutationObserver(() => {
      if (root.querySelector(pending) === null) finish();
    });
    const timeout = setTimeout(finish, 8000);
    function finish(): void {
      observer.disconnect();
      clearTimeout(timeout);
      resolve();
    }
    observer.observe(root, {
      childList: true,
      subtree: true,
      attributeFilter: ["data-tg-share-image-pending"],
    });
  });
}

/** MDI 图标字体族名 */
const MDI_FONT_FAMILY = "Material Design Icons";

type ShareFontSpec = {
  /** 字体族 */
  family: string;
  /** Vite 资源 URL */
  url: string;
  /** \@font-face format */
  format: string;
};

/** 分享图需要显式嵌入的字体（与 assets/fonts、--font-text/--font-title 对齐） */
const SHARE_FONT_SPECS: ReadonlyArray<ShareFontSpec> = [
  { family: "Genshin", url: fontGenshinUrl, format: "truetype" },
  { family: "Genshin-Light", url: fontGenshinLightUrl, format: "truetype" },
  { family: "JetBrians mono", url: fontJetbrainsUrl, format: "truetype" },
  { family: "JetBrians mono Bold", url: fontJetbrainsBoldUrl, format: "truetype" },
  { family: MDI_FONT_FAMILY, url: mdiWoff2Url, format: "woff2" },
];

/**
 * 一组分享字体的缓存项
 * @since Beta v0.14.2
 */
type ShareFontEmbed = {
  /** 用于缓存去重的键 */
  key: string;
  /** SVG 中使用的 \@font-face CSS */
  css: string;
  /** 本次嵌入实际使用的字体 */
  specs: ReadonlyArray<ShareFontSpec>;
  /** 由本模块加入 document.fonts 的字体 */
  fontFaces: Array<FontFace>;
  /** 正在使用该缓存的截图数量 */
  refs: number;
  /** 空闲清理定时器 */
  cleanupTimer?: ReturnType<typeof setTimeout>;
  /** 空闲清理延迟；冷启动测速为 0 */
  idleMs: number;
  /** SVG 字体预热状态 */
  svgWarmed: boolean;
  /** 并发截图共享的预热任务 */
  svgWarmupTask?: Promise<void>;
};

/**
 * 字体嵌入结果
 * @since Beta v0.14.2
 */
type ShareFontEmbedResult = Pick<ShareFontEmbed, "css" | "fontFaces">;

/**
 * 一次分享截图持有的字体租约
 * @since Beta v0.14.2
 */
type ShareFontLease = {
  /** SVG 中使用的 \@font-face CSS */
  css: string;
  /** 预热 SVG 字体；并发调用共享同一任务 */
  warmup: () => Promise<void>;
  /** 释放一次截图引用，幂等 */
  release: () => void;
};

/** 连续截图复用字体的短暂空闲窗口；到期后释放 data URL 与显式 FontFace */
const SHARE_FONT_CACHE_IDLE_MS = 15_000;
/** 已完成的字体嵌入缓存，引用归零后延迟清理 */
const shareFontCache = new Map<string, ShareFontEmbed>();
/** 进行中的字体嵌入，避免冷启动/并发截图重复拉取 */
const shareFontEmbedTasks = new Map<string, Promise<ShareFontEmbed | undefined>>();

/**
 * Blob 转 data URL
 * @since Beta v0.12.0
 * @param blob - Blob
 * @returns data URL
 */
async function blobToDataUrl(blob: Blob): Promise<string> {
  return await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        resolve(reader.result);
        return;
      }
      reject(new Error("FileReader 未返回字符串"));
    };
    reader.onerror = () => {
      reject(reader.error ?? new Error("FileReader 读取失败"));
    };
    reader.readAsDataURL(blob);
  });
}

/**
 * 等待指定毫秒
 * @since Beta v0.12.0
 * @param ms - 毫秒
 * @returns 无返回值
 */
function waitShareMs(ms: number): Promise<void> {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

/**
 * 将 Canvas 编码为 PNG ArrayBuffer，不经过 Base64 中间态
 * @since Beta v0.14.2
 * @param canvas - 截图画布
 * @returns PNG 图片数据
 */
function canvasToPngArrayBuffer(canvas: HTMLCanvasElement): Promise<ArrayBuffer> {
  return new Promise<ArrayBuffer>((resolve, reject) => {
    canvas.toBlob((blob) => {
      if (blob === null) {
        reject(new Error("无法转换图片为 PNG"));
        return;
      }
      try {
        void blob.arrayBuffer().then(resolve, reject);
      } catch (e) {
        reject(e);
      }
    }, "image/png");
  });
}

/**
 * 释放 Canvas backing store
 * @since Beta v0.14.2
 * @param canvas - 截图画布
 * @returns 无返回值
 */
function releaseShareCanvas(canvas: HTMLCanvasElement): void {
  canvas.width = 0;
  canvas.height = 0;
}

/**
 * 构建 \@font-face CSS，并用 FontFace 解码进 document.fonts
 * @since Beta v0.14.2
 * @param specs - 字体列表
 * @param logTag - 日志标签
 * @returns 字体嵌入结果；全部失败时为 undefined
 */
async function embedShareFontSpecs(
  specs: ReadonlyArray<ShareFontSpec>,
  logTag: string,
): Promise<ShareFontEmbedResult | undefined> {
  const cssParts: Array<string> = [];
  const fontFaces: Array<FontFace> = [];

  for (const spec of specs) {
    try {
      const res = await fetch(spec.url);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const blob = await res.blob();
      const dataUrl = await blobToDataUrl(blob);
      cssParts.push(
        [
          `@font-face{`,
          `font-family:"${spec.family}";`,
          `font-style:normal;`,
          `font-weight:normal;`,
          `font-display:block;`,
          `src:url("${dataUrl}") format("${spec.format}");`,
          `}`,
        ].join(""),
      );
      try {
        const face = new FontFace(spec.family, `url("${dataUrl}")`, {
          style: "normal",
          weight: "normal",
          display: "block",
        });
        await face.load();
        document.fonts.add(face);
        fontFaces.push(face);
        try {
          await document.fonts.load(`normal 16px "${spec.family}"`, "字UID Aa1");
        } catch (e) {
          await TGLogger.Warn(`${logTag} FontFace ${spec.family} 检测失败: ${e}`);
        }
      } catch (e) {
        await TGLogger.Warn(`${logTag} FontFace ${spec.family} 失败: ${e}`);
      }
      await TGLogger.Info(`${logTag} 已嵌入 ${spec.family} ${formatByteSize(blob.size)}`);
    } catch (e) {
      await TGLogger.Warn(`${logTag} ${spec.family} 失败: ${e}`);
    }
  }

  if (cssParts.length === 0) {
    await TGLogger.Warn(`${logTag} 未嵌入任何分享字体`);
    return undefined;
  }

  try {
    await document.fonts.ready;
  } catch {
    // 字体就绪检测失败时仍继续
  }
  return { css: cssParts.join("\n"), fontFaces };
}

/**
 * 规范化 computed font-family 中的字体族名
 * @since Beta v0.14.2
 * @param family - 字体族名
 * @returns 规范化后的字体族名
 */
function normalizeShareFontFamily(family: string): string {
  return family
    .trim()
    .replace(/^["']|["']$/g, "")
    .toLowerCase();
}

/**
 * 收集 computed style 中的字体族名（包括生成伪元素）
 * @since Beta v0.14.2
 * @param root - 分享截图根节点
 * @returns 字体族名集合；读取失败时为 undefined
 */
function collectShareFontFamilies(root: HTMLElement): Set<string> | undefined {
  const families = new Set<string>();
  const elements: Array<Element> = [root, ...Array.from(root.querySelectorAll("*"))];
  for (const element of elements) {
    const styles: Array<CSSStyleDeclaration> = [];
    try {
      styles.push(getComputedStyle(element));
      for (const pseudo of ["::before", "::after"]) {
        const style = getComputedStyle(element, pseudo);
        if (style.content !== "" && style.content !== "none") styles.push(style);
      }
    } catch {
      // 个别 WebView 不支持 computed style 时保守使用完整字体集合
      return undefined;
    }
    for (const style of styles) {
      for (const family of style.fontFamily.split(",")) {
        const normalized = normalizeShareFontFamily(family);
        if (normalized !== "") families.add(normalized);
      }
    }
  }
  return families;
}

/**
 * 按分享根节点实际引用的字体族选择嵌入字体，并保留中文 fallback
 * @since Beta v0.14.2
 * @param root - 分享截图根节点
 * @returns 需要嵌入的字体规格
 */
function resolveShareFontSpecs(root: HTMLElement): ReadonlyArray<ShareFontSpec> {
  const families = collectShareFontFamilies(root);
  if (families === undefined) return SHARE_FONT_SPECS;
  const selected = new Set<string>();
  for (const spec of SHARE_FONT_SPECS) {
    if (families.has(normalizeShareFontFamily(spec.family))) selected.add(spec.family);
  }

  // 全局 --font-text/--font-title 的 fallback 必须和首选等宽字体一起保留。
  if (families.has(normalizeShareFontFamily("JetBrians mono"))) {
    selected.add("Genshin-Light");
  }
  if (families.has(normalizeShareFontFamily("JetBrians mono Bold"))) {
    selected.add("Genshin");
  }

  // 无法可靠读取 computed style 时沿用完整集合，避免分享图缺字或缺图标。
  if (selected.size === 0) return SHARE_FONT_SPECS;
  return SHARE_FONT_SPECS.filter((spec) => selected.has(spec.family));
}

/**
 * 为字体规格生成稳定缓存键
 * @since Beta v0.14.2
 * @param specs - 字体规格
 * @returns 缓存键
 */
function getShareFontCacheKey(specs: ReadonlyArray<ShareFontSpec>): string {
  return specs.map((spec) => `${spec.family}\u0000${spec.url}\u0000${spec.format}`).join("\u0001");
}

/**
 * 清理一次字体缓存引用
 * @since Beta v0.14.2
 * @param entry - 字体缓存
 * @returns 无返回值
 */
function releaseShareFontEntry(entry: ShareFontEmbed): void {
  if (entry.refs <= 0) return;
  entry.refs -= 1;
  if (entry.refs !== 0) return;
  trimIdleShareFontEntries(entry);
  const dispose = (): void => {
    if (entry.refs !== 0 || shareFontCache.get(entry.key) !== entry) return;
    if (entry.cleanupTimer !== undefined) {
      clearTimeout(entry.cleanupTimer);
      entry.cleanupTimer = undefined;
    }
    shareFontCache.delete(entry.key);
    for (const face of entry.fontFaces) document.fonts.delete(face);
  };
  if (entry.idleMs === 0) {
    dispose();
    return;
  }
  if (entry.cleanupTimer !== undefined) clearTimeout(entry.cleanupTimer);
  entry.cleanupTimer = setTimeout(dispose, entry.idleMs);
}

/**
 * 只保留一个闲置字体组合，避免不同分享根节点组合累计驻留
 * @since Beta v0.14.2
 * @param except - 保留的闲置项
 * @returns 无返回值
 */
function trimIdleShareFontEntries(except?: ShareFontEmbed): void {
  for (const entry of shareFontCache.values()) {
    if (entry !== except && entry.refs === 0) {
      if (entry.cleanupTimer !== undefined) clearTimeout(entry.cleanupTimer);
      shareFontCache.delete(entry.key);
      for (const face of entry.fontFaces) document.fonts.delete(face);
    }
  }
}

/**
 * 创建带幂等释放的字体租约
 * @since Beta v0.14.2
 * @param entry - 字体缓存
 * @returns 字体租约
 */
function createShareFontLease(entry: ShareFontEmbed): ShareFontLease {
  let released = false;
  return {
    css: entry.css,
    warmup: () => warmupShareSvgFonts(entry),
    release: () => {
      if (released) return;
      released = true;
      releaseShareFontEntry(entry);
    },
  };
}

/**
 * 拉取并短暂缓存分享用字体，转为 data URL \@font-face
 * @since Beta v0.14.2
 * @param specs - 需要嵌入的字体规格
 * @param logTag - 日志标签
 * @param idleMs - 引用归零后的缓存保留时间，0 表示立即释放
 * @returns 字体租约；全部失败时为 undefined
 */
async function acquireShareFontEmbed(
  specs: ReadonlyArray<ShareFontSpec>,
  logTag: string,
  idleMs: number = SHARE_FONT_CACHE_IDLE_MS,
): Promise<ShareFontLease | undefined> {
  if (specs.length === 0) return undefined;
  const key = getShareFontCacheKey(specs);
  const cached = shareFontCache.get(key);
  if (cached !== undefined) {
    if (cached.cleanupTimer !== undefined) {
      clearTimeout(cached.cleanupTimer);
      cached.cleanupTimer = undefined;
    }
    cached.refs += 1;
    return createShareFontLease(cached);
  }
  trimIdleShareFontEntries();

  let task = shareFontEmbedTasks.get(key);
  if (task === undefined) {
    task = (async () => {
      const result = await embedShareFontSpecs(specs, logTag);
      if (result === undefined) return undefined;
      const entry: ShareFontEmbed = {
        key,
        ...result,
        specs,
        refs: 0,
        idleMs,
        svgWarmed: false,
      };
      return entry;
    })();
    shareFontEmbedTasks.set(key, task);
  }

  try {
    const entry = await task;
    if (entry === undefined) return undefined;
    if (entry.cleanupTimer !== undefined) {
      clearTimeout(entry.cleanupTimer);
      entry.cleanupTimer = undefined;
    }
    entry.refs += 1;
    shareFontCache.set(key, entry);
    return createShareFontLease(entry);
  } finally {
    if (shareFontEmbedTasks.get(key) === task) shareFontEmbedTasks.delete(key);
  }
}

/**
 * 加载图片并尝试 decode
 * @since Beta v0.12.0
 * @param url - 图片 URL
 * @returns 图片元素
 */
async function loadShareWarmupImage(url: string): Promise<HTMLImageElement> {
  const img = new Image();
  img.decoding = "sync";
  await new Promise<void>((resolve) => {
    img.onload = () => resolve();
    img.onerror = () => resolve();
    img.src = url;
  });
  try {
    await img.decode();
  } catch {
    // 解码失败仍尝试绘制
  }
  return img;
}

/**
 * 判断图片是否画出浅色像素（预热 SVG 白字是否已出现）
 * @since Beta v0.14.2
 * @param img - 图片
 * @returns 是否已有文字墨迹
 */
function shareWarmupImageHasInk(img: HTMLImageElement): boolean {
  if (img.naturalWidth <= 0 || img.naturalHeight <= 0) return false;
  const canvas = document.createElement("canvas");
  canvas.width = img.naturalWidth;
  canvas.height = img.naturalHeight;
  const ctx = canvas.getContext("2d");
  if (ctx === null) {
    canvas.width = 0;
    canvas.height = 0;
    return false;
  }
  try {
    ctx.drawImage(img, 0, 0);
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] < 32) continue;
      if (data[i] > 40 || data[i + 1] > 40 || data[i + 2] > 40) return true;
    }
  } catch {
    return false;
  } finally {
    canvas.width = 0;
    canvas.height = 0;
  }
  return false;
}

/**
 * 预热 SVG foreignObject 内的 \@font-face。
 * Chromium 把 SVG 当 Image 绘制时，onload 早于字体解码；font-display:block
 * 会让首次截图文字空白，第二次才命中字体缓存。
 * @since Beta v0.14.2
 * @param entry - 字体缓存
 * @returns 无返回值
 */
async function warmupShareSvgFonts(entry: ShareFontEmbed): Promise<void> {
  if (entry.svgWarmed) return;
  if (entry.svgWarmupTask !== undefined) return await entry.svgWarmupTask;

  const task = (async () => {
    const spans = entry.specs
      .map((spec) => {
        const probe = spec.family === MDI_FONT_FAMILY ? "\u{f0003}" : "字Aa1";
        return `<span style="font-family:'${spec.family}';font-size:24px;color:#ffffff">${probe}</span>`;
      })
      .join("");
    const svg =
      `<svg xmlns="http://www.w3.org/2000/svg" width="120" height="36">` +
      `<foreignObject width="100%" height="100%">` +
      `<div xmlns="http://www.w3.org/1999/xhtml" style="background:#000000;display:flex">` +
      `<style>${entry.css}</style>${spans}</div></foreignObject></svg>`;
    const blob = new Blob([svg], { type: "image/svg+xml;charset=utf-8" });
    const deadline = Date.now() + 4000;

    while (Date.now() < deadline) {
      const url = URL.createObjectURL(blob);
      try {
        const img = await loadShareWarmupImage(url);
        if (shareWarmupImageHasInk(img)) {
          entry.svgWarmed = true;
          await TGLogger.Info(`[TGShare][warmupShareSvgFonts] SVG 字体已就绪`);
          return;
        }
      } finally {
        URL.revokeObjectURL(url);
      }
      await waitShareMs(80);
    }

    entry.svgWarmed = true;
    await TGLogger.Warn(`[TGShare][warmupShareSvgFonts] 预热超时，继续截图`);
  })();
  entry.svgWarmupTask = task;
  try {
    await task;
  } finally {
    if (entry.svgWarmupTask === task) entry.svgWarmupTask = undefined;
  }
}

/**
 * 临时让图标节点自身声明 MDI 字体族（foreignObject 路线才能收集到该字体）
 * @since Beta v0.12.0
 * @param root - 截图根节点
 * @returns 还原函数
 */
function patchShareIconFonts(root: HTMLElement): () => void {
  const patched: Array<{ el: HTMLElement; fontFamily: string }> = [];
  const icons = root.querySelectorAll<HTMLElement>(".mdi, .v-icon");
  for (const el of Array.from(icons)) {
    patched.push({ el, fontFamily: el.style.fontFamily });
    el.style.fontFamily = `"${MDI_FONT_FAMILY}"`;
  }
  return () => {
    for (const item of patched) {
      item.el.style.fontFamily = item.fontFamily;
    }
  };
}

/**
 * 将 clone 中重复的图集 URL 提升为根节点 CSS 变量
 * @since Beta v0.12.0
 * @param root - modern-screenshot 的 clone 根节点
 * @returns 无返回值
 */
function hoistShareBackdropAtlasStyles(root: HTMLElement): void {
  const backgrounds = new Map<string, string>();
  const nodes = [
    ...(root.hasAttribute(SHARE_BACKDROP_ATLAS_ATTR) ? [root] : []),
    ...Array.from(root.querySelectorAll<HTMLElement>(`[${SHARE_BACKDROP_ATLAS_ATTR}]`)),
  ];
  for (const node of nodes) {
    const marker = node.getAttribute(SHARE_BACKDROP_ATLAS_ATTR);
    if (marker === null) continue;
    const cssVar = `--tg-share-bd-atlas-${marker}`;
    let background = backgrounds.get(marker);
    if (background === undefined) {
      const hoisted = root.style.getPropertyValue(cssVar);
      background = hoisted === "" ? node.style.backgroundImage : hoisted;
      if (background === "") continue;
      backgrounds.set(marker, background);
      if (hoisted === "") root.style.setProperty(cssVar, background);
    }
    node.style.backgroundImage = `var(${cssVar})`;
  }
}

/**
 * 将图集 CSS 变量里的 blob URL 只嵌入一次，并清理 clone 标记
 * @since Beta v0.12.0
 * @param svg - modern-screenshot 创建的 foreignObject SVG
 * @returns 无返回值
 */
async function embedShareBackdropAtlasStyles(svg: SVGSVGElement): Promise<void> {
  const foreignObject = svg.querySelector("foreignObject");
  const root = foreignObject?.firstElementChild;
  if (!(root instanceof HTMLElement)) return;
  hoistShareBackdropAtlasStyles(root);

  const markers = new Set<string>();
  const nodes = [
    ...(root.hasAttribute(SHARE_BACKDROP_ATLAS_ATTR) ? [root] : []),
    ...Array.from(root.querySelectorAll<HTMLElement>(`[${SHARE_BACKDROP_ATLAS_ATTR}]`)),
  ];
  for (const node of nodes) {
    const marker = node.getAttribute(SHARE_BACKDROP_ATLAS_ATTR);
    if (marker !== null) markers.add(marker);
    node.removeAttribute(SHARE_BACKDROP_ATLAS_ATTR);
  }

  await Promise.all(
    [...markers].map(async (marker) => {
      const cssVar = `--tg-share-bd-atlas-${marker}`;
      const background = root.style.getPropertyValue(cssVar);
      const matched = /^url\(["']?(blob:[^"')]+)["']?\)$/.exec(background.trim());
      if (matched === null) return;
      try {
        const response = await fetch(matched[1]);
        if (!response.ok) return;
        const dataUrl = await blobToDataUrl(await response.blob());
        root.style.setProperty(cssVar, `url("${dataUrl}")`);
      } catch {
        // blob URL 在本次截图完成前仍有效，转换失败时保留原值
      }
    }),
  );
}

/**
 * 解析 backdrop-filter 中的 blur 像素值
 * @since Beta v0.12.0
 * @param value - computed backdrop-filter
 * @returns blur 像素；无法解析时为 0
 */
function parseBackdropBlurPx(value: string): number {
  const matched = /blur\(\s*([\d.]+)\s*px\s*\)/i.exec(value);
  if (matched === null) return 0;
  return Number(matched[1]);
}

/**
 * 解析 border-radius 为画布像素半径
 * @since Beta v0.12.0
 * @param value - computed border-radius
 * @param width - 元素宽
 * @param height - 元素高
 * @returns 四角半径（px）
 */
function parseBorderRadiusPx(
  value: string,
  width: number,
  height: number,
): { tl: number; tr: number; br: number; bl: number } {
  const parts = value
    .split(" ")
    .map((p) => p.trim())
    .filter((p) => p !== "");
  const toPx = (token: string): number => {
    if (token.endsWith("%")) {
      const pct = Number(token.slice(0, -1));
      if (Number.isNaN(pct)) return 0;
      return (Math.min(width, height) * pct) / 100;
    }
    return Number.parseFloat(token) || 0;
  };
  if (parts.length === 0) return { tl: 0, tr: 0, br: 0, bl: 0 };
  if (parts.length === 1) {
    const r = toPx(parts[0]);
    return { tl: r, tr: r, br: r, bl: r };
  }
  if (parts.length === 2) {
    const a = toPx(parts[0]);
    const b = toPx(parts[1]);
    return { tl: a, tr: b, br: a, bl: b };
  }
  if (parts.length === 3) {
    return { tl: toPx(parts[0]), tr: toPx(parts[1]), br: toPx(parts[2]), bl: toPx(parts[1]) };
  }
  return {
    tl: toPx(parts[0]),
    tr: toPx(parts[1]),
    br: toPx(parts[2]),
    bl: toPx(parts[3]),
  };
}

/**
 * Blob 转 HTMLImageElement
 * @since Beta v0.12.0
 * @param blob - 图片 Blob
 * @returns 图片元素与可释放 URL
 */
async function blobToImage(blob: Blob): Promise<{ img: HTMLImageElement; url: string }> {
  const url = URL.createObjectURL(blob);
  const img = new Image();
  img.decoding = "sync";
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error("backdrop 快照解码失败"));
    };
    img.src = url;
  });
  return { img, url };
}

type ShareBoxRect = { left: number; top: number; width: number; height: number };
type ShareCornerRadius = { tl: number; tr: number; br: number; bl: number };
type SharePseudoKind = "::before" | "::after";

/**
 * 伪元素是否生成了可布局盒子
 * @since Beta v0.12.0
 * @param style - getComputedStyle(..., "::before"| "::after")
 * @returns 是否存在盒子
 */
function hasGeneratedPseudoBox(style: CSSStyleDeclaration): boolean {
  if (style.display === "none") return false;
  const content = style.content;
  return content !== "none" && content !== "normal";
}

/**
 * 读取节点上 backdrop-filter 的 blur 像素
 * @since Beta v0.12.0
 * @param style - computed style
 * @returns blur 像素；无毛玻璃时为 0
 */
function readBackdropBlurPx(style: CSSStyleDeclaration): number {
  const backdrop = style.getPropertyValue("backdrop-filter");
  const webkitBackdrop = style.getPropertyValue("-webkit-backdrop-filter");
  const filterValue = [backdrop, webkitBackdrop].find((value) => value !== "" && value !== "none");
  return parseBackdropBlurPx(filterValue ?? "");
}

/**
 * 解析 CSS 长度（px / %）
 * @since Beta v0.12.0
 * @param value - 声明值
 * @param base - 百分比基准
 * @returns 像素；auto / 无法解析时为 undefined
 */
function parseCssLengthPx(value: string, base: number): number | undefined {
  const token = value.trim();
  if (token === "" || token === "auto") return undefined;
  if (token.endsWith("%")) {
    const pct = Number.parseFloat(token);
    if (Number.isNaN(pct)) return undefined;
    return (base * pct) / 100;
  }
  const px = Number.parseFloat(token);
  if (Number.isNaN(px)) return undefined;
  return px;
}

/**
 * 估算伪元素相对视口的盒子（absolute / fixed 按 containing block）
 * @since Beta v0.12.0
 * @param host - 宿主元素
 * @param pseudoStyle - 伪元素 computed style
 * @returns 视口坐标盒子；无效时为 undefined
 */
function resolvePseudoBoxRect(
  host: HTMLElement,
  pseudoStyle: CSSStyleDeclaration,
): ShareBoxRect | undefined {
  const hostRect = host.getBoundingClientRect();
  const hostCs = getComputedStyle(host);
  const borderLeft = Number.parseFloat(hostCs.borderLeftWidth) || 0;
  const borderTop = Number.parseFloat(hostCs.borderTopWidth) || 0;
  const borderRight = Number.parseFloat(hostCs.borderRightWidth) || 0;
  const borderBottom = Number.parseFloat(hostCs.borderBottomWidth) || 0;
  const position = pseudoStyle.position;

  let cbLeft = hostRect.left;
  let cbTop = hostRect.top;
  let cbWidth = hostRect.width;
  let cbHeight = hostRect.height;
  if (position === "absolute") {
    cbLeft = hostRect.left + borderLeft;
    cbTop = hostRect.top + borderTop;
    cbWidth = Math.max(0, hostRect.width - borderLeft - borderRight);
    cbHeight = Math.max(0, hostRect.height - borderTop - borderBottom);
  } else if (position === "fixed") {
    cbLeft = 0;
    cbTop = 0;
    cbWidth = window.innerWidth;
    cbHeight = window.innerHeight;
  }

  const top = parseCssLengthPx(pseudoStyle.top, cbHeight);
  const right = parseCssLengthPx(pseudoStyle.right, cbWidth);
  const bottom = parseCssLengthPx(pseudoStyle.bottom, cbHeight);
  const left = parseCssLengthPx(pseudoStyle.left, cbWidth);
  let width = parseCssLengthPx(pseudoStyle.width, cbWidth);
  let height = parseCssLengthPx(pseudoStyle.height, cbHeight);

  if (width === undefined) {
    if (left !== undefined && right !== undefined) width = Math.max(0, cbWidth - left - right);
    else width = cbWidth;
  }
  if (height === undefined) {
    if (top !== undefined && bottom !== undefined) height = Math.max(0, cbHeight - top - bottom);
    else height = cbHeight;
  }
  if (width <= 0 || height <= 0) return undefined;

  let x = cbLeft;
  let y = cbTop;
  if (left !== undefined) x = cbLeft + left;
  else if (right !== undefined) x = cbLeft + cbWidth - right - width;
  if (top !== undefined) y = cbTop + top;
  else if (bottom !== undefined) y = cbTop + cbHeight - bottom - height;

  return { left: x, top: y, width, height };
}

/**
 * 收集叠在伪元素之上、快照时应隐藏的宿主子节点
 * @since Beta v0.12.0
 * @param host - 伪元素宿主
 * @param pseudoStyle - 伪元素 computed style
 * @returns 需临时隐藏的子元素
 */
function collectChildrenAbovePseudo(
  host: HTMLElement,
  pseudoStyle: CSSStyleDeclaration,
): Array<HTMLElement> {
  const parsedZ = Number.parseInt(pseudoStyle.zIndex, 10);
  const pseudoZ = Number.isNaN(parsedZ) ? 0 : parsedZ;
  const above: Array<HTMLElement> = [];
  for (const child of Array.from(host.children)) {
    if (!(child instanceof HTMLElement)) continue;
    const childZ = Number.parseInt(getComputedStyle(child).zIndex, 10);
    if (Number.isNaN(childZ) || childZ <= pseudoZ) continue;
    above.push(child);
  }
  return above;
}

type BakedBackdropDraw = {
  sw: number;
  sh: number;
  sx: number;
  sy: number;
  pad: number;
  blurDraw: number;
  radius: ShareCornerRadius;
};

const SHARE_BACKDROP_ATLAS_ATTR = "data-tg-share-bd-atlas";
/** 背景快照克隆体中需要隐藏的真实节点 */
const SHARE_BACKDROP_HIDE_ATTR = "data-tg-share-bd-hide";
/** 毛玻璃区域少于该数量时走主线程，避免拉起 Worker 的开销 */
const SHARE_BACKDROP_WORKER_MIN = 8;
/** blur 批量回传 ImageBitmap，可高于 CPU 核数 */
const SHARE_BACKDROP_WORKER_MAX = 16;
/** 每个 Worker 一轮处理的毛玻璃数量，减少 postMessage */
const SHARE_BACKDROP_BATCH = 24;
/** 单张毛玻璃图集边长上限，避免超大 Canvas 编码失败 */
const SHARE_BACKDROP_ATLAS_MAX_SIZE = 2048;
/** 图集小图间隔，避免缩放采样串色 */
const SHARE_BACKDROP_ATLAS_GAP = 1;

/**
 * 向调用方发送当前分享截图进度
 * @since Beta v0.13.2
 * @param onProgress - 可选的进度回调
 * @param progress - 当前阶段的进度
 */
function reportShareProgress(
  onProgress: TGApp.App.Share.ProgressCallback | undefined,
  progress: TGApp.App.Share.Progress,
): void {
  if (onProgress === undefined) return;
  onProgress(progress);
}

/**
 * 将毛玻璃盒子换算为快照像素上的绘制参数
 * @since Beta v0.12.0
 * @param snapshot - 根节点快照
 * @param rootRect - 根节点视口矩形
 * @param box - 毛玻璃视口矩形
 * @param radius - 圆角（CSS px）
 * @param blurPx - blur（CSS px）
 * @returns 快照像素绘制参数；根节点无效时为空
 */
function resolveBakedBackdropDraw(
  snapshot: HTMLImageElement,
  rootRect: DOMRect,
  box: ShareBoxRect,
  radius: ShareCornerRadius,
  blurPx: number,
): BakedBackdropDraw | undefined {
  if (rootRect.width <= 0 || rootRect.height <= 0) return undefined;
  if (snapshot.naturalWidth <= 0 || snapshot.naturalHeight <= 0) return undefined;
  const scaleX = snapshot.naturalWidth / rootRect.width;
  const scaleY = snapshot.naturalHeight / rootRect.height;
  const sw = Math.max(1, Math.round(box.width * scaleX));
  const sh = Math.max(1, Math.round(box.height * scaleY));
  const sx = (box.left - rootRect.left) * scaleX;
  const sy = (box.top - rootRect.top) * scaleY;
  const blurDraw = blurPx * scaleX;
  return {
    sw,
    sh,
    sx,
    sy,
    pad: Math.ceil(blurDraw * 2),
    blurDraw,
    radius: {
      tl: radius.tl * scaleX,
      tr: radius.tr * scaleX,
      br: radius.br * scaleX,
      bl: radius.bl * scaleX,
    },
  };
}

/**
 * 将毛玻璃区域绘制为圆角 PNG data URL
 * @since Beta v0.13.2
 * @param snapshot - 隐藏毛玻璃后的根节点快照
 * @param rootRect - 根节点视口矩形
 * @param box - 毛玻璃视口矩形
 * @param radius - 圆角（CSS px）
 * @param blurPx - blur（CSS px）
 * @param tint - 半透明底色
 * @returns data URL；失败时为 undefined
 */
function renderBakedBackdropDataUrl(
  snapshot: HTMLImageElement,
  rootRect: DOMRect,
  box: ShareBoxRect,
  radius: ShareCornerRadius,
  blurPx: number,
  tint: string,
): string | undefined {
  const draw = resolveBakedBackdropDraw(snapshot, rootRect, box, radius, blurPx);
  if (draw === undefined) return undefined;

  const canvas = document.createElement("canvas");
  canvas.width = draw.sw;
  canvas.height = draw.sh;
  const ctx = canvas.getContext("2d");
  if (ctx === null) return undefined;

  const tileCanvas = document.createElement("canvas");
  tileCanvas.width = draw.sw;
  tileCanvas.height = draw.sh;
  const tileCtx = tileCanvas.getContext("2d");
  if (tileCtx === null) return undefined;
  tileCtx.drawImage(snapshot, draw.sx, draw.sy, draw.sw, draw.sh, 0, 0, draw.sw, draw.sh);

  const sampleCanvas = document.createElement("canvas");
  sampleCanvas.width = draw.sw + draw.pad * 2;
  sampleCanvas.height = draw.sh + draw.pad * 2;
  const sampleCtx = sampleCanvas.getContext("2d");
  if (sampleCtx === null) return undefined;
  drawMirroredBackdropTiles(sampleCtx, tileCanvas, draw.sw, draw.sh, draw.pad);

  const blurCanvas = document.createElement("canvas");
  blurCanvas.width = sampleCanvas.width;
  blurCanvas.height = sampleCanvas.height;
  const blurCtx = blurCanvas.getContext("2d");
  if (blurCtx === null) return undefined;
  drawShareBackdropBlur(blurCtx, sampleCtx, draw.blurDraw);

  ctx.beginPath();
  ctx.moveTo(draw.radius.tl, 0);
  ctx.lineTo(draw.sw - draw.radius.tr, 0);
  ctx.quadraticCurveTo(draw.sw, 0, draw.sw, draw.radius.tr);
  ctx.lineTo(draw.sw, draw.sh - draw.radius.br);
  ctx.quadraticCurveTo(draw.sw, draw.sh, draw.sw - draw.radius.br, draw.sh);
  ctx.lineTo(draw.radius.bl, draw.sh);
  ctx.quadraticCurveTo(0, draw.sh, 0, draw.sh - draw.radius.bl);
  ctx.lineTo(0, draw.radius.tl);
  ctx.quadraticCurveTo(0, 0, draw.radius.tl, 0);
  ctx.closePath();
  ctx.clip();
  ctx.drawImage(blurCanvas, draw.pad, draw.pad, draw.sw, draw.sh, 0, 0, draw.sw, draw.sh);
  if (tint !== "" && tint !== "rgba(0, 0, 0, 0)" && tint !== "transparent") {
    ctx.fillStyle = tint;
    ctx.fillRect(0, 0, draw.sw, draw.sh);
  }
  return canvas.toDataURL("image/png");
}

/** 用中心图块的镜像平铺填满 blur 采样区，避免根节点边缘混入透明像素 */
function drawMirroredBackdropTiles(
  ctx: CanvasRenderingContext2D,
  tile: CanvasImageSource,
  width: number,
  height: number,
  pad: number,
): void {
  const minX = Math.floor(-pad / width);
  const maxX = Math.ceil((width + pad) / width);
  const minY = Math.floor(-pad / height);
  const maxY = Math.ceil((height + pad) / height);
  for (let y = minY; y < maxY; y += 1) {
    for (let x = minX; x < maxX; x += 1) {
      const flipX = Math.abs(x) % 2 === 1;
      const flipY = Math.abs(y) % 2 === 1;
      const dx = pad + x * width;
      const dy = pad + y * height;
      ctx.save();
      ctx.translate(dx + (flipX ? width : 0), dy + (flipY ? height : 0));
      ctx.scale(flipX ? -1 : 1, flipY ? -1 : 1);
      ctx.drawImage(tile, 0, 0, width, height);
      ctx.restore();
    }
  }
}

/**
 * 当前环境是否可用 OffscreenCanvas Worker 做 blur
 * @since Beta v0.12.0
 * @returns 是否走 Worker
 */
function canUseShareBackdropWorkers(): boolean {
  return (
    typeof Worker !== "undefined" &&
    typeof OffscreenCanvas !== "undefined" &&
    typeof createImageBitmap === "function"
  );
}

/**
 * 从快照裁出毛玻璃盒子的中心图块
 * @since Beta v0.12.0
 * @param snapshot - 根节点快照
 * @param draw - 快照像素绘制参数
 * @returns 裁切结果；区域无效时为空
 */
async function cropShareBackdropBitmap(
  snapshot: HTMLImageElement | ImageBitmap,
  draw: BakedBackdropDraw,
): Promise<ImageBitmap | undefined> {
  const srcW = "naturalWidth" in snapshot ? snapshot.naturalWidth : snapshot.width;
  const srcH = "naturalHeight" in snapshot ? snapshot.naturalHeight : snapshot.height;
  const cropX = Math.max(0, Math.min(srcW - 1, Math.round(draw.sx)));
  const cropY = Math.max(0, Math.min(srcH - 1, Math.round(draw.sy)));
  const cropW = Math.min(draw.sw, srcW - cropX);
  const cropH = Math.min(draw.sh, srcH - cropY);
  if (cropW < 1 || cropH < 1) return undefined;
  return await createImageBitmap(snapshot, cropX, cropY, cropW, cropH, {
    resizeWidth: draw.sw,
    resizeHeight: draw.sh,
    resizeQuality: "high",
  });
}

type ShareBackdropBakeJob = {
  box: ShareBoxRect;
  radius: ShareCornerRadius;
  blurPx: number;
  tint: string;
};

type ShareBakedFill = {
  url: string;
  x: number;
  y: number;
  atlasW: number;
  atlasH: number;
  atlasId?: number;
};

type ShareBackdropTile = {
  index: number;
  bitmap: ImageBitmap;
  sw: number;
  sh: number;
};

type ShareBackdropAtlasPlacement = ShareBackdropTile & {
  x: number;
  y: number;
};

type ShareBackdropAtlasPage = {
  placements: Array<ShareBackdropAtlasPlacement>;
  width: number;
  height: number;
};

/**
 * 用 Worker 池并行烘焙毛玻璃区域，失败则回退主线程
 * @since Beta v0.13.2
 * @param snapshot - 根节点快照
 * @param rootRect - 根节点视口矩形
 * @param jobs - 烘焙任务
 * @param onProgress - 毛玻璃烘焙进度回调
 * @param allowAtlas - 是否允许通过 Worker 生成图集
 * @returns 与 jobs 对齐的填充（图集或单图）
 */
async function renderBakedBackdropUrls(
  snapshot: HTMLImageElement,
  rootRect: DOMRect,
  jobs: Array<ShareBackdropBakeJob>,
  onProgress?: TGApp.App.Share.ProgressCallback,
  allowAtlas: boolean = true,
): Promise<Array<ShareBakedFill | undefined>> {
  if (jobs.length === 0) return [];
  reportShareProgress(onProgress, { phase: "bake", current: 0, total: jobs.length });
  if (allowAtlas && jobs.length >= SHARE_BACKDROP_WORKER_MIN && canUseShareBackdropWorkers()) {
    try {
      return await renderBakedBackdropUrlsWithWorkers(snapshot, rootRect, jobs, onProgress);
    } catch (error) {
      await TGLogger.Warn(
        `[TGShare][renderBakedBackdropUrls] Worker 烘焙失败，回退主线程: ${error}`,
      );
    }
  }
  const fills: Array<ShareBakedFill | undefined> = [];
  for (let index = 0; index < jobs.length; index += 1) {
    const job = jobs[index];
    const url = renderBakedBackdropDataUrl(
      snapshot,
      rootRect,
      job.box,
      job.radius,
      job.blurPx,
      job.tint,
    );
    fills.push(url === undefined ? undefined : { url, x: 0, y: 0, atlasW: 0, atlasH: 0 });
    reportShareProgress(onProgress, { phase: "bake", current: index + 1, total: jobs.length });
  }
  return fills;
}

/**
 * 将一批烘焙任务交给 Worker 并等待 ImageBitmap
 * @since Beta v0.12.0
 * @param worker - blur Worker
 * @param items - 批量请求
 * @returns 批量结果
 */
function postShareBackdropBlurBatch(
  worker: Worker,
  items: Array<ShareBackdropBlurRequest>,
): Promise<ShareBackdropBlurBatchResponse["items"]> {
  return new Promise((resolve, reject) => {
    const handleMessage = (event: MessageEvent<ShareBackdropBlurBatchResponse>): void => {
      worker.removeEventListener("message", handleMessage);
      worker.removeEventListener("error", handleError);
      resolve(event.data.items);
    };
    const handleError = (event: ErrorEvent): void => {
      worker.removeEventListener("message", handleMessage);
      worker.removeEventListener("error", handleError);
      reject(event.error ?? new Error(event.message));
    };
    worker.addEventListener("message", handleMessage);
    worker.addEventListener("error", handleError);
    const transfer = items.map((item) => item.bitmap);
    const req: ShareBackdropBlurBatchRequest = { items };
    worker.postMessage(req, transfer);
  });
}

/**
 * 把 Worker 回传的小图分装成边长受控的图集
 * @since Beta v0.12.0
 * @param tiles - 已绘制的毛玻璃小图
 * @returns 图集页面及各区域坐标
 */
function packShareBackdropAtlasPages(
  tiles: Array<ShareBackdropTile>,
): Array<ShareBackdropAtlasPage> {
  const pages: Array<ShareBackdropAtlasPage> = [];
  let placements: Array<ShareBackdropAtlasPlacement> = [];
  let cursorX = 0;
  let cursorY = 0;
  let rowH = 0;
  let pageW = 0;

  function pushPage(): void {
    if (placements.length === 0) return;
    pages.push({ placements, width: pageW, height: cursorY + rowH });
    placements = [];
    cursorX = 0;
    cursorY = 0;
    rowH = 0;
    pageW = 0;
  }

  for (const tile of [...tiles].sort((left, right) => left.index - right.index)) {
    if (tile.sw > SHARE_BACKDROP_ATLAS_MAX_SIZE || tile.sh > SHARE_BACKDROP_ATLAS_MAX_SIZE) {
      pushPage();
      pages.push({ placements: [{ ...tile, x: 0, y: 0 }], width: tile.sw, height: tile.sh });
      continue;
    }
    if (
      cursorX > 0 &&
      cursorX + tile.sw + SHARE_BACKDROP_ATLAS_GAP > SHARE_BACKDROP_ATLAS_MAX_SIZE
    ) {
      cursorY += rowH + SHARE_BACKDROP_ATLAS_GAP;
      cursorX = 0;
      rowH = 0;
    }
    if (placements.length > 0 && cursorY + tile.sh > SHARE_BACKDROP_ATLAS_MAX_SIZE) {
      pushPage();
    }
    placements.push({ ...tile, x: cursorX, y: cursorY });
    cursorX += tile.sw + SHARE_BACKDROP_ATLAS_GAP;
    rowH = Math.max(rowH, tile.sh);
    pageW = Math.max(pageW, cursorX - SHARE_BACKDROP_ATLAS_GAP);
  }
  pushPage();
  return pages;
}

/**
 * 编码图集页面，并换算为 CSS 像素背景定位
 * @since Beta v0.12.0
 * @param tiles - 已绘制的毛玻璃小图
 * @param scaleX - 快照横向缩放
 * @param scaleY - 快照纵向缩放
 * @returns 与任务序号对齐的图集填充
 */
async function encodeShareBackdropAtlases(
  tiles: Array<ShareBackdropTile>,
  scaleX: number,
  scaleY: number,
): Promise<{ fills: Array<ShareBakedFill | undefined>; atlasCount: number }> {
  const pages = packShareBackdropAtlasPages(tiles);
  const fills: Array<ShareBakedFill | undefined> = [];
  const urls: Array<string> = [];
  try {
    for (let pageIndex = 0; pageIndex < pages.length; pageIndex += 1) {
      const page = pages[pageIndex];
      const canvas = document.createElement("canvas");
      canvas.width = Math.max(1, page.width);
      canvas.height = Math.max(1, page.height);
      const ctx = canvas.getContext("2d");
      if (ctx === null) throw new Error("毛玻璃图集 Canvas 2d 不可用");
      for (const placement of page.placements) {
        ctx.drawImage(placement.bitmap, placement.x, placement.y);
        placement.bitmap.close();
      }
      const blob = await new Promise<Blob | null>((resolve) => {
        canvas.toBlob((next) => resolve(next), "image/webp", 0.92);
      });
      if (blob === null) throw new Error("毛玻璃图集编码失败");
      const url = URL.createObjectURL(blob);
      urls.push(url);
      for (const placement of page.placements) {
        while (fills.length <= placement.index) fills.push(undefined);
        fills[placement.index] = {
          url,
          x: placement.x / scaleX,
          y: placement.y / scaleY,
          atlasW: page.width / scaleX,
          atlasH: page.height / scaleY,
          atlasId: pageIndex,
        };
      }
    }
    return { fills, atlasCount: pages.length };
  } catch (error) {
    for (const url of urls) URL.revokeObjectURL(url);
    for (const tile of tiles) tile.bitmap.close();
    throw error;
  }
}

/**
 * 最多 16 个 Worker 批量 blur，主线程拼图集后只编码一次
 * @since Beta v0.13.2
 * @param snapshot - 根节点快照
 * @param rootRect - 根节点视口矩形
 * @param jobs - 烘焙任务
 * @param onProgress - Worker 批量烘焙的进度回调
 * @returns 与 jobs 对齐的图集填充
 */
async function renderBakedBackdropUrlsWithWorkers(
  snapshot: HTMLImageElement,
  rootRect: DOMRect,
  jobs: Array<ShareBackdropBakeJob>,
  onProgress?: TGApp.App.Share.ProgressCallback,
): Promise<Array<ShareBakedFill | undefined>> {
  const workerCount = Math.min(SHARE_BACKDROP_WORKER_MAX, jobs.length);
  const workers = Array.from({ length: workerCount }, () => new ShareBackdropWorker());
  const tiles: Array<ShareBackdropTile> = [];
  let next = 0;
  let completed = 0;
  const blurStarted = performance.now();
  const scaleX = snapshot.naturalWidth / rootRect.width;
  const scaleY = snapshot.naturalHeight / rootRect.height;
  const source = await createImageBitmap(snapshot);
  try {
    await Promise.all(
      workers.map(async (worker) => {
        while (next < jobs.length) {
          const batchIdx: Array<number> = [];
          while (batchIdx.length < SHARE_BACKDROP_BATCH && next < jobs.length) {
            const index = next;
            next += 1;
            batchIdx.push(index);
          }
          const reqs: Array<ShareBackdropBlurRequest> = [];
          try {
            for (const index of batchIdx) {
              const job = jobs[index];
              const draw = resolveBakedBackdropDraw(
                snapshot,
                rootRect,
                job.box,
                job.radius,
                job.blurPx,
              );
              if (draw === undefined) continue;
              const bitmap = await cropShareBackdropBitmap(source, draw);
              if (bitmap === undefined) continue;
              reqs.push({
                id: index,
                bitmap,
                sw: draw.sw,
                sh: draw.sh,
                pad: draw.pad,
                blurDraw: draw.blurDraw,
                radius: draw.radius,
                tint: job.tint,
              });
            }
            if (reqs.length > 0) {
              const items = await postShareBackdropBlurBatch(worker, reqs);
              for (const item of items) {
                if (item.bitmap === undefined) continue;
                const req = reqs.find((entry) => entry.id === item.id);
                if (req === undefined) {
                  item.bitmap.close();
                  continue;
                }
                tiles.push({
                  index: item.id,
                  bitmap: item.bitmap,
                  sw: req.sw,
                  sh: req.sh,
                });
              }
            }
          } catch (error) {
            for (const req of reqs) req.bitmap.close();
            await TGLogger.Warn(`[TGShare][renderBakedBackdropUrlsWithWorkers] 批次失败: ${error}`);
          } finally {
            completed += batchIdx.length;
            reportShareProgress(onProgress, {
              phase: "bake",
              current: completed,
              total: jobs.length,
            });
          }
        }
      }),
    );
    const atlas = await encodeShareBackdropAtlases(tiles, scaleX, scaleY);
    await TGLogger.Info(
      `[TGShare][renderBakedBackdropUrlsWithWorkers] ${jobs.length} 处 · ${workerCount} workers · ${atlas.atlasCount} atlas · ${Math.round(performance.now() - blurStarted)}ms`,
    );
    return atlas.fills;
  } catch (error) {
    for (const tile of tiles) tile.bitmap.close();
    throw error;
  } finally {
    source.close();
    for (const worker of workers) worker.terminate();
  }
}

/**
 * 快速路径：去掉 backdrop-filter，保留原半透明底色（alpha 底色 foreignObject 可截；勿加深以免发黑）
 * @since Beta v0.12.0
 * @param root - 截图根节点
 * @returns 还原函数
 */
function flattenShareBackdropFilters(root: HTMLElement): () => void {
  type FlatPatch = {
    el: HTMLElement;
    backdropFilter: string;
    webkitBackdropFilter: string;
  };
  const patches: Array<FlatPatch> = [];
  const nodes = [root, ...Array.from(root.querySelectorAll<HTMLElement>("*"))];
  for (const el of nodes) {
    if (el === root) continue;
    const style = getComputedStyle(el);
    const blurPx = readBackdropBlurPx(style);
    if (blurPx <= 0) continue;
    patches.push({
      el,
      backdropFilter: el.style.backdropFilter,
      webkitBackdropFilter: el.style.getPropertyValue("-webkit-backdrop-filter"),
    });
    el.style.backdropFilter = "none";
    el.style.setProperty("-webkit-backdrop-filter", "none");
  }
  return () => {
    for (const item of patches) {
      item.el.style.backdropFilter = item.backdropFilter;
      if (item.webkitBackdropFilter === "") {
        item.el.style.removeProperty("-webkit-backdrop-filter");
      } else {
        item.el.style.setProperty("-webkit-backdrop-filter", item.webkitBackdropFilter);
      }
    }
  };
}

/** 毛玻璃节点超过该阈值时改用 flatten，避免角色列表等大图二次全量截图 */
const SHARE_BACKDROP_BAKE_MAX = 24;

type ShareBackdropMode = boolean | "auto" | "none";

/**
 * 大图按图片数量提高 worker 并发（须为 2 的幂，modern-screenshot 用位运算分发）
 * @since Beta v0.12.0
 * @param root - 截图根节点
 * @returns worker 数量
 */
function resolveShareWorkerNumber(root: HTMLElement): number {
  const imageCount = root.querySelectorAll("img").length;
  if (imageCount >= 256) return 8;
  if (imageCount >= 64) return 4;
  return 1;
}

/**
 * 按策略准备毛玻璃：强制时整页烘焙，自动模式下的大列表按卡片局部烘焙
 * @since Beta v0.13.2
 * @param root - 截图根节点
 * @param mode - true 强制烘焙 / false 强制 flatten / none 跳过 / auto 按数量选全局或局部烘焙
 * @param onProgress - 背景快照和毛玻璃烘焙的进度回调
 * @param blurScale - 毛玻璃模糊强度的缩放系数
 * @returns 还原函数
 */
async function prepareShareBackdrops(
  root: HTMLElement,
  mode: ShareBackdropMode = "auto",
  onProgress?: TGApp.App.Share.ProgressCallback,
  blurScale: number = 1,
): Promise<() => void> {
  if (mode === "none") return () => {};
  if (mode === false) {
    return flattenShareBackdropFilters(root);
  }

  let elementCount = 0;
  let pseudoCount = 0;
  const nodes = [root, ...Array.from(root.querySelectorAll<HTMLElement>("*"))];
  for (const el of nodes) {
    if (el !== root && readBackdropBlurPx(getComputedStyle(el)) > 0) elementCount += 1;
    for (const pseudo of <const>["::before", "::after"]) {
      const style = getComputedStyle(el, pseudo);
      if (!hasGeneratedPseudoBox(style)) continue;
      if (readBackdropBlurPx(style) > 0) pseudoCount += 1;
    }
  }
  const count = elementCount + pseudoCount;
  if (count === 0) return () => {};

  const useLocal = mode === "auto" && pseudoCount === 0 && elementCount > SHARE_BACKDROP_BAKE_MAX;
  if (useLocal) {
    await TGLogger.Info(
      `[TGShare][prepareShareBackdrops] 毛玻璃元素 ${elementCount} 处，改用局部烘焙`,
    );
    return await bakeShareBackdropFiltersLocal(root, onProgress, blurScale);
  }
  return await bakeShareBackdropFilters(root, onProgress, blurScale);
}

type ShareBackdropElementPatch = {
  el: HTMLElement;
  backdropFilter: string;
  webkitBackdropFilter: string;
  background: string;
  backgroundImage: string;
  backgroundSize: string;
  backgroundPosition: string;
  backgroundRepeat: string;
  backgroundColor: string;
  visibility: string;
  atlasMarker: string | null;
};

type ShareBackdropElementTarget = {
  el: HTMLElement;
  blurPx: number;
  radius: ShareCornerRadius;
  tint: string;
};

type ShareNestedBackdropElementTarget = {
  target: ShareBackdropElementTarget;
  host: HTMLElement;
  depth: number;
};

/**
 * 收集存在毛玻璃祖先的真实节点，并按由外到内排序
 * @since Beta v0.12.0
 */
function collectNestedBackdropElementTargets(
  targets: Array<ShareBackdropElementTarget>,
): Array<ShareNestedBackdropElementTarget> {
  const targetElements = new Set(targets.map(({ el }) => el));
  const nestedTargets: Array<ShareNestedBackdropElementTarget> = [];
  for (const target of targets) {
    let host: HTMLElement | undefined;
    let depth = 0;
    let ancestor = target.el.parentElement;
    while (ancestor !== null) {
      if (targetElements.has(ancestor)) {
        host ??= ancestor;
        depth += 1;
      }
      ancestor = ancestor.parentElement;
    }
    if (host !== undefined) nestedTargets.push({ target, host, depth });
  }
  return nestedTargets.sort((left, right) => left.depth - right.depth);
}

/**
 * 在外层毛玻璃已写回 DOM 后，由外到内重新烘焙嵌套毛玻璃
 * @since Beta v0.13.2
 * @param nestedTargets - 按由外到内顺序排列的嵌套毛玻璃目标
 * @param progressOffset - 进入嵌套烘焙前已处理的目标数
 * @param progressTotal - 整个烘焙阶段的目标总数
 * @param onProgress - 累计烘焙进度回调
 */
async function rebakeNestedShareBackdropElements(
  nestedTargets: Array<ShareNestedBackdropElementTarget>,
  progressOffset: number,
  progressTotal: number,
  onProgress?: TGApp.App.Share.ProgressCallback,
): Promise<void> {
  const { domToBlob } = await loadModernScreenshot();
  for (let index = 0; index < nestedTargets.length; index += 1) {
    const { target, host } = nestedTargets[index];
    const previousMarker = target.el.getAttribute(SHARE_BACKDROP_HIDE_ATTR);
    target.el.setAttribute(SHARE_BACKDROP_HIDE_ATTR, "1");
    let snapshotUrl: string | undefined;
    try {
      const hostRect = host.getBoundingClientRect();
      const targetRect = target.el.getBoundingClientRect();
      if (
        hostRect.width <= 0 ||
        hostRect.height <= 0 ||
        targetRect.width <= 0 ||
        targetRect.height <= 0
      ) {
        continue;
      }
      const blob = await domToBlob(host, {
        scale: 1,
        backgroundColor: null,
        filter: shareIgnoreFilter,
        timeout: 30000,
        font: false,
        workerUrl,
        workerNumber: 1,
        onCloneNode: (cloned) => {
          hideShareBackdropCloneTargets(cloned);
          if (cloned instanceof HTMLElement) hoistShareBackdropAtlasStyles(cloned);
        },
        onCreateForeignObjectSvg: embedShareBackdropAtlasStyles,
      });
      const loaded = await blobToImage(blob);
      snapshotUrl = loaded.url;
      const dataUrl = renderBakedBackdropDataUrl(
        loaded.img,
        hostRect,
        {
          left: targetRect.left,
          top: targetRect.top,
          width: targetRect.width,
          height: targetRect.height,
        },
        target.radius,
        target.blurPx,
        target.tint,
      );
      if (dataUrl !== undefined) applyBakedElementBackdrop(target.el, dataUrl);
    } catch (error) {
      await TGLogger.Warn(`[TGShare][rebakeNestedShareBackdropElements] 嵌套烘焙失败: ${error}`);
    } finally {
      if (previousMarker === null) target.el.removeAttribute(SHARE_BACKDROP_HIDE_ATTR);
      else target.el.setAttribute(SHARE_BACKDROP_HIDE_ATTR, previousMarker);
      if (snapshotUrl !== undefined) URL.revokeObjectURL(snapshotUrl);
      reportShareProgress(onProgress, {
        phase: "bake",
        current: progressOffset + index + 1,
        total: progressTotal,
      });
    }
  }
}

/**
 * 有限并发执行异步任务
 * @since Beta v0.12.0
 */
async function runPool(
  count: number,
  concurrency: number,
  worker: (index: number) => Promise<void>,
): Promise<void> {
  let next = 0;
  const runners = Array.from({ length: Math.min(concurrency, count) }, async () => {
    while (next < count) {
      const index = next;
      next += 1;
      await worker(index);
    }
  });
  await Promise.all(runners);
}

/**
 * 将烘焙结果写回真实毛玻璃节点
 * @since Beta v0.12.0
 */
function applyBakedElementBackdrop(el: HTMLElement, fill: string | ShareBakedFill): void {
  const url = typeof fill === "string" ? fill : fill.url;
  el.style.backdropFilter = "none";
  el.style.setProperty("-webkit-backdrop-filter", "none");
  el.style.backgroundColor = "transparent";
  el.style.backgroundImage = `url("${url}")`;
  if (typeof fill === "string" || fill.atlasW <= 0 || fill.atlasH <= 0) {
    el.removeAttribute(SHARE_BACKDROP_ATLAS_ATTR);
    el.style.backgroundPosition = "0 0";
    el.style.backgroundRepeat = "no-repeat";
    el.style.backgroundSize = "100% 100%";
    return;
  }
  el.setAttribute(SHARE_BACKDROP_ATLAS_ATTR, `${fill.atlasId ?? 0}`);
  el.style.backgroundRepeat = "no-repeat";
  el.style.backgroundSize = `${fill.atlasW}px ${fill.atlasH}px`;
  el.style.backgroundPosition = `${-fill.x}px ${-fill.y}px`;
}

/**
 * 还原毛玻璃节点样式
 * @since Beta v0.12.0
 */
function restoreBakedElementPatches(patches: Array<ShareBackdropElementPatch>): void {
  for (const item of patches) {
    item.el.style.backdropFilter = item.backdropFilter;
    if (item.webkitBackdropFilter === "") {
      item.el.style.removeProperty("-webkit-backdrop-filter");
    } else {
      item.el.style.setProperty("-webkit-backdrop-filter", item.webkitBackdropFilter);
    }
    item.el.style.background = item.background;
    item.el.style.backgroundImage = item.backgroundImage;
    item.el.style.backgroundSize = item.backgroundSize;
    item.el.style.backgroundPosition = item.backgroundPosition;
    item.el.style.backgroundRepeat = item.backgroundRepeat;
    item.el.style.backgroundColor = item.backgroundColor;
    item.el.style.visibility = item.visibility;
    if (item.atlasMarker === null) {
      item.el.removeAttribute(SHARE_BACKDROP_ATLAS_ATTR);
    } else {
      item.el.setAttribute(SHARE_BACKDROP_ATLAS_ATTR, item.atlasMarker);
    }
  }
}

/**
 * 收集根下真实节点毛玻璃目标
 * @since Beta v0.12.0
 */
function collectBackdropElementTargets(
  root: HTMLElement,
  blurScale: number,
): Array<ShareBackdropElementTarget> {
  const targets: Array<ShareBackdropElementTarget> = [];
  const nodes = [root, ...Array.from(root.querySelectorAll<HTMLElement>("*"))];
  for (const el of nodes) {
    if (el === root) continue;
    const style = getComputedStyle(el);
    const blurPx = readBackdropBlurPx(style);
    if (blurPx <= 0) continue;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) continue;
    targets.push({
      el,
      blurPx: blurPx * blurScale,
      radius: parseBorderRadiusPx(style.borderRadius, rect.width, rect.height),
      tint: style.backgroundColor,
    });
  }
  return targets;
}

/**
 * 仅在 modern-screenshot 的克隆体中隐藏毛玻璃目标，避免真实 DOM 的图像层失效
 * @since Beta v0.12.0
 * @param cloned - 截图克隆根节点
 * @returns 无返回值
 */
function hideShareBackdropCloneTargets(cloned: Node): void {
  if (!(cloned instanceof HTMLElement)) return;
  const targets = [
    ...(cloned.hasAttribute(SHARE_BACKDROP_HIDE_ATTR) ? [cloned] : []),
    ...Array.from(cloned.querySelectorAll<HTMLElement>(`[${SHARE_BACKDROP_HIDE_ATTR}]`)),
  ];
  for (const target of targets) target.style.visibility = "hidden";
}

/**
 * 大列表局部烘焙：对每个毛玻璃节点，只截其父容器（如名片中段），有限并发
 * @since Beta v0.13.2
 * @param root - 截图根（仅用于收集目标）
 * @param onProgress - 截图进度
 * @param blurScale - blur 值
 * @returns 还原函数
 */
async function bakeShareBackdropFiltersLocal(
  root: HTMLElement,
  onProgress?: TGApp.App.Share.ProgressCallback,
  blurScale: number = 1,
): Promise<() => void> {
  const targets = collectBackdropElementTargets(root, blurScale);
  if (targets.length === 0) return () => {};
  const nestedTargets = collectNestedBackdropElementTargets(targets);
  const nestedElements = new Set(nestedTargets.map(({ target }) => target.el));
  const baseTargets = targets.filter(({ el }) => !nestedElements.has(el));

  const patches: Array<ShareBackdropElementPatch> = targets.map(({ el }) => ({
    el,
    backdropFilter: el.style.backdropFilter,
    webkitBackdropFilter: el.style.getPropertyValue("-webkit-backdrop-filter"),
    background: el.style.background,
    backgroundImage: el.style.backgroundImage,
    backgroundSize: el.style.backgroundSize,
    backgroundPosition: el.style.backgroundPosition,
    backgroundRepeat: el.style.backgroundRepeat,
    backgroundColor: el.style.backgroundColor,
    visibility: el.style.visibility,
    atlasMarker: el.getAttribute(SHARE_BACKDROP_ATLAS_ATTR),
  }));

  reportShareProgress(onProgress, { phase: "bake", current: 0, total: targets.length });
  let completed = 0;
  await runPool(baseTargets.length, 4, async (index) => {
    const { domToBlob } = await loadModernScreenshot();
    try {
      const target = baseTargets[index];
      const host = target.el.parentElement;
      if (host === null) return;

      const previousMarker = target.el.getAttribute(SHARE_BACKDROP_HIDE_ATTR);
      target.el.setAttribute(SHARE_BACKDROP_HIDE_ATTR, "1");
      let snapshotUrl: string | undefined;
      try {
        const hostRect = host.getBoundingClientRect();
        const elRect = target.el.getBoundingClientRect();
        if (
          hostRect.width <= 0 ||
          hostRect.height <= 0 ||
          elRect.width <= 0 ||
          elRect.height <= 0
        ) {
          return;
        }
        const blob = await domToBlob(host, {
          scale: 1,
          backgroundColor: null,
          filter: shareIgnoreFilter,
          timeout: 30000,
          font: false,
          workerUrl,
          workerNumber: 1,
          onCloneNode: hideShareBackdropCloneTargets,
        });
        const loaded = await blobToImage(blob);
        snapshotUrl = loaded.url;
        const dataUrl = renderBakedBackdropDataUrl(
          loaded.img,
          hostRect,
          {
            left: elRect.left,
            top: elRect.top,
            width: elRect.width,
            height: elRect.height,
          },
          target.radius,
          target.blurPx,
          target.tint,
        );
        if (dataUrl !== undefined) applyBakedElementBackdrop(target.el, dataUrl);
      } catch (e) {
        await TGLogger.Warn(`[TGShare][bakeShareBackdropFiltersLocal] 局部烘焙失败: ${e}`);
      } finally {
        if (previousMarker === null) target.el.removeAttribute(SHARE_BACKDROP_HIDE_ATTR);
        else target.el.setAttribute(SHARE_BACKDROP_HIDE_ATTR, previousMarker);
        if (snapshotUrl !== undefined) URL.revokeObjectURL(snapshotUrl);
      }
    } finally {
      completed += 1;
      reportShareProgress(onProgress, {
        phase: "bake",
        current: completed,
        total: targets.length,
      });
    }
  });
  await rebakeNestedShareBackdropElements(
    nestedTargets,
    baseTargets.length,
    targets.length,
    onProgress,
  );

  return () => {
    restoreBakedElementPatches(patches);
  };
}

/**
 * 将毛玻璃烘焙为圆角背景图（foreignObject 无法正确裁切 backdrop-filter）
 * 同时处理真实节点与 ::before / ::after 伪元素。
 * @since Beta v0.13.2
 * @param root - 截图根节点
 * @param onProgress - 截图进度
 * @param blurScale - blur 值
 * @returns 还原函数
 */
async function bakeShareBackdropFilters(
  root: HTMLElement,
  onProgress?: TGApp.App.Share.ProgressCallback,
  blurScale: number = 1,
): Promise<() => void> {
  type ElementTarget = {
    kind: "element";
    el: HTMLElement;
    blurPx: number;
    radius: ShareCornerRadius;
    tint: string;
  };

  type PseudoTarget = {
    kind: "pseudo";
    el: HTMLElement;
    pseudo: SharePseudoKind;
    attr: string;
    box: ShareBoxRect;
    blurPx: number;
    radius: ShareCornerRadius;
    tint: string;
  };

  type BackdropTarget = ElementTarget | PseudoTarget;

  const targets: Array<BackdropTarget> = [];
  const nodes = [root, ...Array.from(root.querySelectorAll<HTMLElement>("*"))];
  for (const el of nodes) {
    if (el !== root) {
      const style = getComputedStyle(el);
      const blurPx = readBackdropBlurPx(style);
      if (blurPx > 0) {
        const rect = el.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) {
          targets.push({
            kind: "element",
            el,
            blurPx: blurPx * blurScale,
            radius: parseBorderRadiusPx(style.borderRadius, rect.width, rect.height),
            tint: style.backgroundColor,
          });
        }
      }
    }

    for (const pseudo of <const>["::before", "::after"]) {
      const style = getComputedStyle(el, pseudo);
      if (!hasGeneratedPseudoBox(style)) continue;
      const blurPx = readBackdropBlurPx(style);
      if (blurPx <= 0) continue;
      const box = resolvePseudoBoxRect(el, style);
      if (box === undefined) continue;
      targets.push({
        kind: "pseudo",
        el,
        pseudo,
        attr: pseudo === "::before" ? "data-tg-share-bd-before" : "data-tg-share-bd-after",
        box,
        blurPx: blurPx * blurScale,
        radius: parseBorderRadiusPx(style.borderRadius, box.width, box.height),
        tint: style.backgroundColor,
      });
    }
  }
  if (targets.length === 0) return () => {};

  const elementTargets = targets.filter((t): t is ElementTarget => t.kind === "element");
  const pseudoTargets = targets.filter((t): t is PseudoTarget => t.kind === "pseudo");
  const nestedElementTargets = collectNestedBackdropElementTargets(elementTargets);
  const bakeTotal = targets.length + nestedElementTargets.length;

  const elementPatches: Array<ShareBackdropElementPatch> = elementTargets.map(({ el }) => ({
    el,
    backdropFilter: el.style.backdropFilter,
    webkitBackdropFilter: el.style.getPropertyValue("-webkit-backdrop-filter"),
    background: el.style.background,
    backgroundImage: el.style.backgroundImage,
    backgroundSize: el.style.backgroundSize,
    backgroundPosition: el.style.backgroundPosition,
    backgroundRepeat: el.style.backgroundRepeat,
    backgroundColor: el.style.backgroundColor,
    visibility: el.style.visibility,
    atlasMarker: el.getAttribute(SHARE_BACKDROP_ATLAS_ATTR),
  }));

  const aboveTargets: Array<HTMLElement> = [];
  const aboveSeen = new Set<HTMLElement>();
  for (const target of pseudoTargets) {
    const pseudoStyle = getComputedStyle(target.el, target.pseudo);
    for (const child of collectChildrenAbovePseudo(target.el, pseudoStyle)) {
      if (aboveSeen.has(child)) continue;
      aboveSeen.add(child);
      aboveTargets.push(child);
    }
  }

  let styleEl: HTMLStyleElement | undefined;
  for (const item of elementPatches) item.el.setAttribute(SHARE_BACKDROP_HIDE_ATTR, "1");
  for (const item of aboveTargets) item.setAttribute(SHARE_BACKDROP_HIDE_ATTR, "1");
  for (const target of pseudoTargets) target.el.setAttribute(target.attr, "1");

  const cleanupSnapshotMarks = (): void => {
    for (const item of elementPatches) item.el.removeAttribute(SHARE_BACKDROP_HIDE_ATTR);
    for (const item of aboveTargets) item.removeAttribute(SHARE_BACKDROP_HIDE_ATTR);
  };

  const cleanupPseudoMarks = (): void => {
    styleEl?.remove();
    cleanupSnapshotMarks();
    for (const target of pseudoTargets) {
      target.el.removeAttribute(target.attr);
    }
  };

  let snapshot: HTMLImageElement;
  let snapshotUrl: string | undefined;
  const { domToBlob } = await loadModernScreenshot();
  try {
    reportShareProgress(onProgress, { phase: "snapshot", current: 0, total: 1 });
    const scale =
      targets.length > SHARE_BACKDROP_BAKE_MAX ? 1 : Math.min(window.devicePixelRatio || 1, 2);
    const blob = await domToBlob(root, {
      scale,
      backgroundColor: null,
      filter: shareIgnoreFilter,
      timeout: 60000,
      // 烘焙快照只需像素，跳过字体嵌入以加速
      font: false,
      workerUrl,
      workerNumber: resolveShareWorkerNumber(root),
      drawImageInterval: 0,
      onCloneNode: (cloned) => {
        hideShareBackdropCloneTargets(cloned);
        if (!(cloned instanceof HTMLElement) || pseudoTargets.length === 0) return;
        const cloneStyle = cloned.ownerDocument.createElement("style");
        cloneStyle.textContent = pseudoTargets
          .map((target) => `[${target.attr}]${target.pseudo}{visibility:hidden!important}`)
          .join("");
        cloned.insertBefore(cloneStyle, cloned.firstChild);
      },
    });
    const loaded = await blobToImage(blob);
    snapshot = loaded.img;
    snapshotUrl = loaded.url;
    reportShareProgress(onProgress, { phase: "snapshot", current: 1, total: 1 });
  } catch (e) {
    cleanupPseudoMarks();
    await TGLogger.Warn(`[TGShare][bakeShareBackdropFilters] 背景快照失败: ${e}`);
    return () => {};
  }

  cleanupSnapshotMarks();

  const rootRect = root.getBoundingClientRect();
  const bakeJobs: Array<ShareBackdropBakeJob> = targets.map((target) => {
    if (target.kind === "element") {
      const rect = target.el.getBoundingClientRect();
      return {
        box: { left: rect.left, top: rect.top, width: rect.width, height: rect.height },
        radius: target.radius,
        blurPx: target.blurPx,
        tint: target.tint,
      };
    }
    return {
      box: target.box,
      radius: target.radius,
      blurPx: target.blurPx,
      tint: target.tint,
    };
  });
  const initialBakeProgress: TGApp.App.Share.ProgressCallback | undefined =
    nestedElementTargets.length === 0
      ? onProgress
      : (progress) => {
          reportShareProgress(
            onProgress,
            progress.phase === "bake" ? { ...progress, total: bakeTotal } : progress,
          );
        };
  const bakedUrls = await renderBakedBackdropUrls(
    snapshot,
    rootRect,
    bakeJobs,
    initialBakeProgress,
    pseudoTargets.length === 0,
  );
  const bakedPseudoRules: Array<string> = [];

  for (let index = 0; index < targets.length; index += 1) {
    const fill = bakedUrls[index];
    if (fill === undefined) continue;
    const target = targets[index];
    if (target.kind === "element") {
      applyBakedElementBackdrop(target.el, fill);
      continue;
    }

    bakedPseudoRules.push(
      `[${target.attr}]${target.pseudo}{` +
        `-webkit-backdrop-filter:none!important;` +
        `backdrop-filter:none!important;` +
        `background-color:transparent!important;` +
        `background-image:url("${fill.url}")!important;` +
        `background-size:100% 100%!important;` +
        `}`,
    );
  }

  if (bakedPseudoRules.length > 0) {
    styleEl = document.createElement("style");
    styleEl.setAttribute("data-tg-share-bd-style", "1");
    styleEl.textContent = bakedPseudoRules.join("");
    document.head.appendChild(styleEl);
  }
  await rebakeNestedShareBackdropElements(
    nestedElementTargets,
    targets.length,
    bakeTotal,
    onProgress,
  );
  if (snapshotUrl !== undefined) URL.revokeObjectURL(snapshotUrl);

  return () => {
    restoreBakedElementPatches(elementPatches);
    cleanupPseudoMarks();
    const blobUrls = new Set(
      bakedUrls
        .map((bake) => bake?.url)
        .filter((url): url is string => url !== undefined && url.startsWith("blob:")),
    );
    for (const url of blobUrls) URL.revokeObjectURL(url);
  };
}

/**
 * 处理分享图 Buffer：按设置写入文件或复制到剪贴板
 * @since Beta v0.12.0
 * @param tag - 日志标签
 * @param fileName - 文件名
 * @param buffer - 图片数据
 * @returns 无返回值
 */
async function handleShareBuffer(
  tag: string,
  fileName: string,
  buffer: ArrayBuffer,
): Promise<void> {
  const size = buffer.byteLength;
  const sizeStr = formatByteSize(size);
  await TGLogger.Info(`[${tag}][${fileName}] 图像大小为 ${sizeStr}`);
  const { shareDefaultFile } = storeToRefs(useAppStore());
  if (shareDefaultFile.value === 0) {
    await saveBufferFile(buffer, fileName);
    return;
  }
  if (typeof shareDefaultFile.value === "number" && size > shareDefaultFile.value * 1024 * 1024) {
    await saveBufferFile(buffer, fileName);
    return;
  }
  try {
    await copyToClipboard(buffer);
    showSnackbar.success(`已将 ${fileName} 复制到剪贴板，大小为 ${sizeStr}`);
    await TGLogger.Info(`[${tag}][${fileName}] 已将图像复制到剪贴板`);
  } catch (e) {
    await TGLogger.Error(`[${tag}][${fileName}] 复制到剪贴板失败 ${e}`);
    await saveBufferFile(buffer, fileName);
  }
}

/** html2canvas 分享图选项。 @since Beta v0.14.4 */
type ShareCanvasOptions = {
  /** 四周留白，单位为 CSS 像素。 */
  padding?: number;
  /** 截图前调整克隆节点。 */
  onClone?: (cloned: HTMLElement) => void;
  /** 支持进度回调的渲染器会报告截图进度。 */
  onProgress?: TGApp.App.Share.ProgressCallback;
};

/**
 * 生成分享截图
 * @since Beta v0.14.4
 * @param fileName - 文件名
 * @param element - 元素
 * @param scale - 缩放比例
 * @param scrollable - 是否可滚动，一般为上下滚动
 * @param options - 克隆节点处理函数或分享图选项
 * @returns 无返回值
 */
export async function generateShareImg(
  fileName: string,
  element: HTMLElement,
  scale: number = 1.5,
  scrollable: boolean = false,
  options: ShareCanvasOptions | ((cloned: HTMLElement) => void) = {},
): Promise<void> {
  await waitForShareImages(element);
  const maxHeight = element.style?.maxHeight;
  if (scrollable) element.style.maxHeight = "100%";
  const {
    padding = 15,
    onClone,
    onProgress,
  } = typeof options === "function" ? { onClone: options } : options;
  const opts: Partial<Options> = {
    ...(onProgress && {
      onProgress: (_phase: string, percent: number) =>
        onProgress({ phase: "capture", current: percent, total: 100 }),
    }),
    backgroundColor: getShareImgBgColor(),
    windowHeight: (scrollable ? element.scrollHeight : element.clientHeight) + padding * 2,
    scale,
    width: element.clientWidth + padding * 2,
    useCORS: true,
    x: -padding,
    y: -padding,
    onclone(_document, cloned) {
      onClone?.(cloned);
      const { height } = cloned.getBoundingClientRect();
      const contentHeight = scrollable ? Math.max(height, cloned.scrollHeight) : height;
      // 忽略节点已被移除，html2canvas 会在回调结束后按此高度创建画布。
      opts.height = Math.ceil(contentHeight) + padding * 2;
    },
  };
  let canvasData: HTMLCanvasElement | undefined;
  try {
    const { default: html2canvas } = await import("@btmuli/html2canvas");
    // @ts-expect-error This expression is not callable.
    canvasData = await html2canvas(element, opts);
  } catch (e) {
    await TGLogger.Error(`[generateShareImg][${fileName}] 生成分享截图失败 ${e}`);
    showSnackbar.error(`生成分享截图失败: ${e}`);
    return;
  } finally {
    if (scrollable) element.style.maxHeight = maxHeight;
  }
  let buffer: ArrayBuffer;
  try {
    if (canvasData === undefined) throw new Error("html2canvas 未返回画布");
    buffer = await canvasToPngArrayBuffer(canvasData);
  } catch (e) {
    await TGLogger.Error(`[generateShareImg][${fileName}] PNG 编码失败 ${e}`);
    showSnackbar.error(`生成分享截图失败: ${e}`);
    return;
  } finally {
    if (canvasData !== undefined) releaseShareCanvas(canvasData);
  }
  await handleShareBuffer("generateShareImg", fileName, buffer);
}

/**
 * modern 截图可选参数
 * @since Beta v0.13.2
 */
export type ShareModernOptions = {
  /** 毛玻璃：true 烘焙 / false flatten / none 跳过 / auto 少量烘焙、过多局部烘焙。默认 auto */
  bakeBackdrop?: ShareBackdropMode;
  /** Canvas 烘焙的 blur 强度系数；用于校准特定分享视图，默认 1 */
  backdropBlurScale?: number;
  /**
   * 外层画布边距（逻辑像素）。只加在截图容器上，不改被截节点的 padding。
   * @since Beta v0.12.0
   */
  ppx?: number;
  /**
   * 快照 / 毛玻璃烘焙 / 最终截图进度
   * @since Beta v0.12.0
   */
  onProgress?: TGApp.App.Share.ProgressCallback;
  /**
   * 截图根节点克隆完成后的处理，仅影响截图副本
   * @since Beta v0.12.4
   */
  onCloneNode?: (cloned: Node) => void;
};

/**
 * 生成分享截图（modern-screenshot）
 * @since Beta v0.12.0
 * @param fileName - 文件名
 * @param element - 元素
 * @param scale - 缩放比例
 * @param scrollable - 是否可滚动，一般为上下滚动
 * @param options - 可选优化项
 * @returns 无返回值
 */
export async function gsiModernScreenshot(
  fileName: string,
  element: HTMLElement,
  scale: number = 1.5,
  scrollable: boolean = false,
  options?: ShareModernOptions,
): Promise<void> {
  let blob: Blob;
  try {
    blob = await captureModernBlob(element, scale, scrollable, undefined, options);
    const paddingPx = options?.ppx ?? 0;
    if (paddingPx > 0) blob = await frameShareBlob(blob, paddingPx, scale);
  } catch (e) {
    await TGLogger.Error(`[gsiModernScreenshot][${fileName}] 生成分享截图失败 ${e}`);
    showSnackbar.error(`生成分享截图失败: ${e}`);
    return;
  }
  await handleShareBuffer("gsiModernScreenshot", fileName, await blob.arrayBuffer());
}

/**
 * 在截图外围铺边距背景，相当于把渲染内容放进新容器，不改动原节点样式
 * @since Beta v0.12.0
 * @param blob - 原始截图
 * @param paddingPx - 逻辑像素边距
 * @param scale - 截图缩放
 * @returns 带边距背景的截图
 */
async function frameShareBlob(blob: Blob, paddingPx: number, scale: number): Promise<Blob> {
  const url = URL.createObjectURL(blob);
  try {
    const img = await loadShareWarmupImage(url);
    if (img.naturalWidth <= 0 || img.naturalHeight <= 0) return blob;
    const pad = Math.round(paddingPx * scale);
    const canvas = document.createElement("canvas");
    canvas.width = img.naturalWidth + pad * 2;
    canvas.height = img.naturalHeight + pad * 2;
    const ctx = canvas.getContext("2d");
    if (ctx === null) return blob;
    ctx.fillStyle = getShareImgBgColor();
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, pad, pad);
    const framed = await new Promise<Blob | null>((resolve) => {
      canvas.toBlob((next) => resolve(next), "image/png");
    });
    if (framed === null) return blob;
    return framed;
  } finally {
    URL.revokeObjectURL(url);
  }
}

/**
 * 为冷启动测速给字体 URL 加防缓存参数
 * @since Beta v0.12.0
 * @param url - 原始 URL
 * @param nonce - 防缓存随机串
 * @returns 带 query 的 URL
 */
function bustShareFontUrl(url: string, nonce: string): string {
  const abs = new URL(url, window.location.href);
  abs.searchParams.set("tgShareCold", nonce);
  return abs.href;
}

/**
 * 在 macOS 导出分享图时，给 SVG 内嵌图片留出解码时间。
 * @since Beta v0.13.2
 * @param element - 截图根节点
 * @param options - 截图选项
 * @returns 分享图 Blob
 */
async function captureMacShareBlob(
  element: HTMLElement,
  options: ModernScreenshotOptions,
): Promise<Blob> {
  const { createContext, destroyContext, domToBlob } = await loadModernScreenshot();
  const context = await createContext(element, options);
  try {
    const onCreateSvg = context.onCreateForeignObjectSvg;
    context.onCreateForeignObjectSvg = async (svg) => {
      await onCreateSvg?.(svg);
      // 固定重绘预算，避免列表图片越多，等待越长。
      if (context.drawImageCount > 0) context.drawImageCount = 6;
    };
    return await domToBlob(context);
  } finally {
    destroyContext(context);
  }
}

/**
 * 仅生成 modern-screenshot Blob（不含保存/剪贴板）
 * @since Beta v0.14.2
 */
async function captureModernBlob(
  element: HTMLElement,
  scale: number,
  scrollable: boolean,
  fontUrlBust?: string,
  options?: ShareModernOptions,
): Promise<Blob> {
  await waitForShareImages(element);
  const { domToBlob } = await loadModernScreenshot();
  const maxHeight = element.style?.maxHeight;
  if (scrollable) element.style.maxHeight = "100%";

  const restoreIconFonts = patchShareIconFonts(element);
  let restoreBackdrop: () => void = () => undefined;
  let fontLease: ShareFontLease | undefined;
  try {
    const specs = resolveShareFontSpecs(element);
    const captureSpecs =
      fontUrlBust === undefined
        ? specs
        : specs.map((spec) => ({
            ...spec,
            url: bustShareFontUrl(spec.url, fontUrlBust),
          }));
    fontLease = await acquireShareFontEmbed(
      captureSpecs,
      `[TGShare][captureModernBlob]${fontUrlBust === undefined ? "" : "[cold]"}`,
      fontUrlBust === undefined ? SHARE_FONT_CACHE_IDLE_MS : 0,
    );
    const shareCss = fontLease?.css;
    if (fontLease === undefined || shareCss === undefined) {
      if (fontUrlBust === undefined) showSnackbar.warn("分享字体嵌入失败，文本样式可能异常");
    } else {
      await fontLease.warmup();
    }

    restoreBackdrop = await prepareShareBackdrops(
      element,
      options?.bakeBackdrop ?? "auto",
      options?.onProgress,
      options?.backdropBlurScale ?? 1,
    );
    const imageCount = element.querySelectorAll("img").length;
    const workerNumber = resolveShareWorkerNumber(element);
    const captureStarted = performance.now();
    const redrawOnMac = platform() === "macos";
    const captureOptions: ModernScreenshotOptions = {
      backgroundColor: getShareRootBgColor(element),
      scale,
      timeout: 120000,
      drawImageInterval: redrawOnMac ? 100 : 0,
      ...(scrollable ? { height: element.scrollHeight } : {}),
      filter: shareIgnoreFilter,
      // 由 modern-screenshot 将已准备的字体 CSS 嵌入 SVG，避免重复注入。
      ...(shareCss !== undefined ? { font: { cssText: shareCss } } : {}),
      workerUrl,
      workerNumber,
      progress: (current, total) => {
        reportShareProgress(options?.onProgress, { phase: "capture", current, total });
      },
      features: {
        restoreScrollPosition: scrollable,
        copyScrollbar: false,
        fixSvgXmlDecode: redrawOnMac,
      },
      onCloneNode: (cloned) => {
        if (cloned instanceof HTMLElement) hoistShareBackdropAtlasStyles(cloned);
        options?.onCloneNode?.(cloned);
      },
      onCreateForeignObjectSvg: embedShareBackdropAtlasStyles,
    };
    const blob = redrawOnMac
      ? await captureMacShareBlob(element, captureOptions)
      : await domToBlob(element, captureOptions);
    await TGLogger.Info(
      `[TGShare][captureModernBlob] ${Math.round(performance.now() - captureStarted)}ms · img ${imageCount} · worker ${workerNumber}`,
    );
    return blob;
  } finally {
    try {
      restoreBackdrop();
    } finally {
      try {
        fontLease?.release();
      } finally {
        try {
          restoreIconFonts();
        } finally {
          if (scrollable) element.style.maxHeight = maxHeight;
        }
      }
    }
  }
}

/**
 * 将浏览器可解码的图像转换为 PNG。
 * @since Beta v0.13.2
 * @param buffer - 原始图片数据
 * @returns PNG 图片数据
 */
export async function convertImageToPng(buffer: ArrayBuffer): Promise<ArrayBuffer> {
  const bitmap = await createImageBitmap(new Blob([buffer]));
  try {
    const canvas = document.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext("2d");
    if (context === null) throw new Error("无法处理图片");
    context.drawImage(bitmap, 0, 0);
    const png = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((blob) => {
        if (blob === null) reject(new Error("无法转换图片为 PNG"));
        else resolve(blob);
      }, "image/png");
    });
    return png.arrayBuffer();
  } finally {
    bitmap.close();
  }
}

/**
 * 复制图片到剪贴板。
 * @since Beta v0.13.2
 * @param buffer - 图片数据
 * @returns 无返回值
 */
export async function copyToClipboard(buffer: ArrayBuffer): Promise<void> {
  if (platform() === "macos") {
    const pngSignature = 0x89504e470d0a1a0an;
    const isPng = buffer.byteLength >= 8 && new DataView(buffer).getBigUint64(0) === pngSignature;
    await writeImage(isPng ? buffer : await convertImageToPng(buffer));
    return;
  }
  const blob = new Blob([buffer], { type: "image/png" });
  await navigator.clipboard.write([new ClipboardItem({ [blob.type]: blob })]);
}

/**
 * 分享截图入口
 * @since Beta v0.12.0
 */
const TGShare = <const>{
  /** html2canvas */
  canvas: generateShareImg,
  /** modern-screenshot */
  modern: gsiModernScreenshot,
};

export default TGShare;
