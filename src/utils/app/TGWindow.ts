/**
 * 窗口创建相关工具函数
 * @since Beta v0.14.4
 */

import showSnackbar from "@comp/func/snackbar.js";
import { core, webviewWindow } from "@tauri-apps/api";
import { invoke } from "@tauri-apps/api/core";
import { PhysicalPosition, PhysicalSize } from "@tauri-apps/api/dpi";
import { currentMonitor, type Monitor, type WindowOptions } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";

import TGLogger from "../system/TGLogger.js";

type TGWindowRequest = {
  url: string;
  title: string;
  width: number;
  height: number;
  resizable: boolean;
  visible: boolean;
};

type TGWindowTask = {
  request: TGWindowRequest;
  promise: Promise<void>;
  settled: boolean;
};

type PostInfo = { postId: string; title?: string };

/**
 * 当前显示器下的窗口物理尺寸与页面缩放。
 * @since Beta v0.14.2
 */
type WindowResizeMetrics = {
  targetSize: PhysicalSize;
  targetZoom: number;
};

const windowTasks = new Map<string, TGWindowTask>();
let appliedMonitorSignature: string | null = null;
let resizeAfterRestore = false;
let mainWindowZoom: { autoZoom: number | null; textScale: number; current: number } | null = null;

function isSameWindowRequest(first: TGWindowRequest, second: TGWindowRequest): boolean {
  return (
    first.url === second.url &&
    first.title === second.title &&
    first.width === second.width &&
    first.height === second.height &&
    first.resizable === second.resizable &&
    first.visible === second.visible
  );
}

function getPostId(value: unknown): string | null {
  if (typeof value === "number") {
    return Number.isSafeInteger(value) && value > 0 ? value.toString() : null;
  }
  if (typeof value !== "string") return null;
  const postId = value.trim();
  if (!/^[1-9]\d*$/.test(postId)) return null;
  return Number.isSafeInteger(Number(postId)) ? postId : null;
}

function getPostInfo(item: unknown): PostInfo | null {
  const postId = getPostId(item);
  if (postId !== null) return { postId };
  if (typeof item !== "object" || item === null || !("postId" in item)) return null;
  const objectPostId = getPostId(item.postId);
  if (objectPostId === null) return null;
  const title = "title" in item && typeof item.title === "string" ? item.title : undefined;
  return { postId: objectPostId, title };
}

/**
 * 标识显示器位置、工作区和缩放，过滤窗口自身移动、调整尺寸产生的重复事件。
 * @since Beta v0.14.2
 * @param screen - 当前显示器
 * @returns 显示器参数签名
 */
function getMonitorSignature(screen: Monitor): string {
  return JSON.stringify([
    screen.name,
    screen.position.x,
    screen.position.y,
    screen.size.width,
    screen.size.height,
    screen.workArea.position.x,
    screen.workArea.position.y,
    screen.workArea.size.width,
    screen.workArea.size.height,
    screen.scaleFactor,
  ]);
}

/**
 * 缩小时让页面适应客户区，放大时最多恢复到当前显示器的原始缩放。
 * @since Beta v0.14.4
 * @param size - 客户区物理尺寸
 * @param designSize - 设计尺寸
 * @param scaleFactor - 显示器缩放
 * @param textScale - 系统文本缩放
 * @param autoZoom - 开启回正时的页面缩放
 * @returns 页面缩放
 */
function getFittedZoom(
  size: PhysicalSize,
  designSize: PhysicalSize,
  scaleFactor: number,
  textScale: number,
  autoZoom: number | null,
): number {
  const zoom =
    Math.min(size.width / designSize.width, size.height / designSize.height) / scaleFactor;
  if (autoZoom !== null) {
    // 自动适配时物理尺寸向下取整，忽略不足一个像素的误差，避免首次显示后二次缩放。
    const scale = autoZoom * scaleFactor * textScale;
    if (
      size.width >= Math.floor(designSize.width * scale) &&
      size.height >= Math.floor(designSize.height * scale)
    ) {
      return autoZoom;
    }
    return zoom / textScale;
  }
  // 手动模式在设计尺寸两侧使用相同的文本缩放基准，避免跨过 1 时跳变。
  return Math.min(zoom, 1) / textScale;
}

/**
 * 计算可用工作区内的窗口尺寸与页面缩放。手动尺寸只收小超出工作区的部分。
 * @since Beta v0.14.4
 * @param screen - 当前显示器
 * @param designSize - 设计尺寸
 * @param textScale - 系统文本缩放
 * @param decorationSize - 窗口边框和标题栏占用的物理尺寸
 * @param manualSize - 需保留的物理尺寸，自动适配时为 null
 * @returns 窗口物理尺寸和页面缩放
 */
function getWindowResizeMetrics(
  screen: Monitor,
  designSize: PhysicalSize,
  textScale: number,
  decorationSize: PhysicalSize,
  manualSize: PhysicalSize | null,
): WindowResizeMetrics {
  const availableWidth = Math.max(1, screen.workArea.size.width - decorationSize.width);
  const availableHeight = Math.max(1, screen.workArea.size.height - decorationSize.height);
  if (manualSize !== null) {
    const width = Math.min(manualSize.width, availableWidth);
    const height = Math.min(manualSize.height, availableHeight);
    const targetSize = new PhysicalSize(width, height);
    return {
      targetSize,
      targetZoom: getFittedZoom(targetSize, designSize, screen.scaleFactor, textScale, null),
    };
  }
  const widthScale = screen.size.width / 1920;
  const heightScale = screen.size.height / 1080;
  const width = designSize.width * widthScale;
  const height = designSize.height * heightScale;
  const fitScale = Math.min(1, availableWidth / width, availableHeight / height);
  return {
    targetSize: new PhysicalSize(
      Math.max(1, Math.floor(width * fitScale)),
      Math.max(1, Math.floor(height * fitScale)),
    ),
    targetZoom: (Math.min(widthScale, heightScale) * fitScale) / (screen.scaleFactor * textScale),
  };
}

/**
 * 跨屏时只在调整后的窗口仍主要位于当前屏幕时改尺寸，避免两屏交界处来回切换。
 * @since Beta v0.14.2
 * @param screen - 当前显示器
 * @param position - 窗口外框左上角的物理坐标
 * @param size - 调整后的外框物理尺寸
 * @returns 当前屏幕是否仍覆盖窗口过半面积
 */
function staysOnMonitor(screen: Monitor, position: PhysicalPosition, size: PhysicalSize): boolean {
  const x = position.x - screen.position.x;
  const y = position.y - screen.position.y;
  const width = Math.min(x + size.width, screen.size.width) - Math.max(x, 0);
  const height = Math.min(y + size.height, screen.size.height) - Math.max(y, 0);
  return width > 0 && height > 0 && width * height > (size.width * size.height) / 2;
}

/**
 * 应用当前显示器的尺寸与缩放，最大化或全屏时只更新缩放并等待恢复。
 * @since Beta v0.14.4
 * @param screen - 当前显示器
 * @param mode - 自动适配、保留手动尺寸或恢复默认尺寸
 * @param monitorChange - 是否由显示器变化触发
 * @returns 是否完成普通窗口的尺寸适配
 */
async function applyResizeForMonitor(
  screen: Monitor,
  mode: "auto" | "manual" | "reset",
  monitorChange: boolean = false,
): Promise<boolean> {
  const windowCur = webviewWindow.getCurrentWebviewWindow();
  const [textScale, innerSize, outerSize, isMaximized, isFullscreen] = await Promise.all([
    invoke<number>("read_text_scale"),
    windowCur.innerSize(),
    windowCur.outerSize(),
    windowCur.isMaximized(),
    windowCur.isFullscreen(),
  ]);
  if (innerSize.width <= 0 || innerSize.height <= 0) return false;
  const designSize = getWindowSize(windowCur.label);
  const defaultSize = new PhysicalSize(
    Math.round(designSize.width * screen.scaleFactor),
    Math.round(designSize.height * screen.scaleFactor),
  );
  const decorationSize = new PhysicalSize(
    Math.max(0, outerSize.width - innerSize.width),
    Math.max(0, outerSize.height - innerSize.height),
  );
  const { targetSize, targetZoom } = getWindowResizeMetrics(
    screen,
    designSize,
    textScale,
    decorationSize,
    mode === "auto" ? null : mode === "manual" ? innerSize : defaultSize,
  );
  const deferred = isMaximized || isFullscreen;
  if (!deferred) {
    const sizeChanged =
      targetSize.width !== innerSize.width || targetSize.height !== innerSize.height;
    if (monitorChange && mode === "auto" && sizeChanged) {
      const targetOuterSize = new PhysicalSize(
        targetSize.width + decorationSize.width,
        targetSize.height + decorationSize.height,
      );
      if (!staysOnMonitor(screen, await windowCur.outerPosition(), targetOuterSize)) return false;
    }
    if (windowCur.label === "TeyvatGuide") {
      // 最小尺寸取适配后基准的一半，避免把初始尺寸或上次拖动结果锁成下限。
      const baseSize =
        mode === "auto"
          ? targetSize
          : getWindowResizeMetrics(screen, designSize, textScale, decorationSize, null).targetSize;
      const minWidth = Math.floor(Math.min(defaultSize.width, baseSize.width) / 2);
      const minHeight = Math.floor(Math.min(defaultSize.height, baseSize.height) / 2);
      await windowCur.setMinSize(
        new PhysicalSize(
          Math.max(1, Math.min(minWidth, targetSize.width)),
          Math.max(1, Math.min(minHeight, targetSize.height)),
        ),
      );
    }
    if (sizeChanged) await windowCur.setSize(targetSize);
  }
  await windowCur.setZoom(targetZoom);
  if (windowCur.label === "TeyvatGuide") {
    mainWindowZoom = {
      autoZoom: mode === "auto" ? targetZoom : null,
      textScale,
      current: targetZoom,
    };
  }
  appliedMonitorSignature = getMonitorSignature(screen);
  resizeAfterRestore = deferred;
  return !deferred;
}

async function openTGWindow(label: string, request: TGWindowRequest): Promise<void> {
  const windowOpt: WindowOptions = {
    title: request.title,
    width: request.width,
    height: request.height,
    resizable: request.resizable,
    visible: request.visible,
  };
  await core.invoke<void>("create_window", { label, url: request.url, option: windowOpt });
}

/**
 * 创建TG窗口
 * @since Beta v0.11.3
 * @param url - 窗口地址
 * @param label - 窗口标签
 * @param title - 窗口标题
 * @param width - 窗口宽度
 * @param height - 窗口高度
 * @param resizable - 是否可调整大小
 * @param visible - 是否可见
 * @returns 无返回值
 */
export function createTGWindow(
  url: string,
  label: string,
  title: string,
  width: number,
  height: number,
  resizable: boolean,
  visible: boolean = true,
): Promise<void> {
  const request: TGWindowRequest = { url, title, width, height, resizable, visible };
  const previousTask = windowTasks.get(label);
  if (
    previousTask !== undefined &&
    !previousTask.settled &&
    isSameWindowRequest(previousTask.request, request)
  ) {
    return previousTask.promise;
  }

  const previousPromise = previousTask?.promise;
  const promise = (
    previousPromise === undefined ? Promise.resolve() : previousPromise.catch(() => undefined)
  ).then(async () => openTGWindow(label, request));
  const task: TGWindowTask = { request, promise, settled: false };
  windowTasks.set(label, task);
  void promise.then(
    () => {
      task.settled = true;
      if (windowTasks.get(label) === task) windowTasks.delete(label);
    },
    () => {
      task.settled = true;
      if (windowTasks.get(label) === task) windowTasks.delete(label);
    },
  );
  return promise;
}

/**
 * 打开帖子
 * @since Beta v0.11.3
 * @param item - 帖子内容或ID
 * @param title - 帖子标题
 * @returns 无返回值
 */
export async function createPost(item: unknown, title?: string): Promise<void> {
  const postInfo = getPostInfo(item);
  if (postInfo === null) {
    showSnackbar.warn("帖子 ID 无效");
    await TGLogger.Warn("[createPost] 无效的帖子参数");
    return;
  }
  const { postId } = postInfo;
  let postTitle: string;
  if (postInfo.title === undefined) {
    postTitle = title ? `Post_${postId} ${title}` : `Post_${postId}`;
  } else {
    postTitle = `Post_${postId} ${postInfo.title}`;
  }
  const postPath = `/post_detail/${postId}`;
  await createTGWindow(postPath, "Sub_window", postTitle, 960, 720, false, false);
  await TGLogger.Info(`[createPost][${postId}] 打开帖子`);
}

/**
 * 打开观测枢
 * @since Beta 0.7.6
 * @param contentId - 观测枢内容ID
 * @returns 无返回值
 */
export async function toObcPage(contentId: number): Promise<void> {
  const obcUrl = `https://bbs.mihoyo.com/ys/obc/content/${contentId}/detail?bbs_presentation_style=no_header`;
  await openUrl(obcUrl);
}

/**
 * 获取不同label下的默认窗口大小
 * @since Beta v0.7.2
 * @param label - 窗口标签
 * @returns 物理大小
 */
export function getWindowSize(label: string): PhysicalSize {
  switch (label) {
    case "TeyvatGuide":
      return new PhysicalSize(1600, 900);
    case "Sub_window":
    case "Dev_JSON":
      return new PhysicalSize(960, 720);
    default:
      return new PhysicalSize(1280, 720);
  }
}

/**
 * 将当前窗口居中于其当前所在的显示器工作区，避免跨平台默认 center 跳回系统主屏。
 * @since Beta v0.14.4
 * @param screen - 可选的已知显示器信息，缺省时自动读取当前显示器
 * @returns 无返回值
 */
export async function centerWindowOnCurrentMonitor(screen?: Monitor | null): Promise<void> {
  const monitor = screen === undefined ? await currentMonitor() : screen;
  const windowCur = webviewWindow.getCurrentWebviewWindow();
  if (monitor === null) {
    await windowCur.center();
    return;
  }
  const outerSize = await windowCur.outerSize();
  await windowCur.setPosition(
    new PhysicalPosition(
      monitor.workArea.position.x +
        Math.max(0, Math.round((monitor.workArea.size.width - outerSize.width) / 2)),
      monitor.workArea.position.y +
        Math.max(0, Math.round((monitor.workArea.size.height - outerSize.height) / 2)),
    ),
  );
}

/**
 * 按当前显示器工作区设置默认窗口大小并居中，屏幕不足时保留适配缩放。
 * @since Beta v0.14.4
 * @returns 无返回值
 */
export async function setWindowPos(): Promise<void> {
  const screen = await currentMonitor();
  if (screen === null) {
    showSnackbar.error("获取屏幕信息失败！", 3000);
    return;
  }
  if (!(await applyResizeForMonitor(screen, "reset"))) return;
  await centerWindowOnCurrentMonitor(screen);
}

/**
 * 更新窗口尺寸与缩放，不主动改变窗口位置。
 * @since Beta v0.14.2
 * @param autoResize - 是否启用自动适配
 * @returns 无返回值
 */
export async function resizeWindow(autoResize: boolean = true): Promise<void> {
  const screen = await currentMonitor();
  if (screen === null) {
    showSnackbar.error("获取屏幕信息失败！", 3000);
    return;
  }
  await applyResizeForMonitor(screen, autoResize ? "auto" : "manual");
}

/**
 * 跨屏或恢复时重新适配，同屏拖动只更新主窗口页面缩放。
 * @since Beta v0.14.4
 * @param autoResize - 是否启用自动适配
 * @returns 是否完成普通窗口的尺寸适配
 */
export async function resizeWindowOnMonitorChange(autoResize: boolean = true): Promise<boolean> {
  const screen = await currentMonitor();
  if (screen === null) return false;
  if (getMonitorSignature(screen) === appliedMonitorSignature) {
    const windowCur = webviewWindow.getCurrentWebviewWindow();
    if (!resizeAfterRestore) {
      if (mainWindowZoom === null) return false;
      const size = await windowCur.innerSize();
      if (size.width <= 0 || size.height <= 0) return false;
      const zoom = getFittedZoom(
        size,
        getWindowSize(windowCur.label),
        screen.scaleFactor,
        mainWindowZoom.textScale,
        mainWindowZoom.autoZoom,
      );
      if (zoom !== mainWindowZoom.current) {
        await windowCur.setZoom(zoom);
        mainWindowZoom.current = zoom;
      }
      return false;
    }
    if ((await windowCur.isMaximized()) || (await windowCur.isFullscreen())) return false;
  }
  return applyResizeForMonitor(screen, autoResize ? "auto" : "manual", true);
}
