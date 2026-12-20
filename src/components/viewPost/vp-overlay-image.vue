<!-- 图片浮窗 -->
<template>
  <TOverlay v-model="visible" :outer-close="outerClose" blur-val="10px" motion="fluent">
    <div class="tpoi-box">
      <div
        ref="VpOiTopRef"
        :style="containerStyle"
        class="tpoi-top"
        @click="onBoxClick"
        @mousedown="onBoxMouseDown"
        @mousemove="onBoxMouseMove"
        @mouseup="onBoxMouseUp"
        @wheel="onWheel"
      >
        <img
          ref="VpOiImgRef"
          :draggable="false"
          :src="localLink"
          :style="imgStyle"
          alt="图片"
          decoding="async"
          @click="onImgClick"
          @load="onImgLoad"
          @mousedown="onImgMouseDown"
          @mousemove="onImgMouseMove"
          @mouseup="onImgMouseUp"
        />
        <div :class="showScaleHint ? 'show' : 'hide'" class="tpoi-scale-hint">
          {{ Math.round(displayScale * 100) }}%
        </div>
      </div>
      <div class="tpoi-tools">
        <span class="tpoi-zoom" role="group" title="缩放">
          <v-icon aria-hidden="true" icon="mdi-magnify" size="16" />
          <span>{{ Math.round(displayScale * 100) }}%</span>
        </span>
        <v-menu :closeOnContentClick="false" :offset="12" :transition="false" location="top center">
          <template #activator="{ props: menuProps }">
            <button
              v-bind="menuProps"
              aria-label="图片信息"
              class="tpoi-tool-btn tg-icon-button"
              title="图片信息"
              type="button"
            >
              <v-icon aria-hidden="true">mdi-information-outline</v-icon>
            </button>
          </template>
          <div aria-label="图片信息" class="tpoi-info" role="group">
            <span v-if="imageInfo.size" class="tpoi-info-item" role="group" title="大小">
              <v-icon aria-hidden="true" icon="mdi-database-outline" size="16" />
              <span>{{ fmtUtil.size(Number(imageInfo.size)) }}</span>
            </span>
            <span
              v-if="imageInfo.width && imageInfo.height"
              class="tpoi-info-item"
              role="group"
              title="尺寸"
            >
              <v-icon aria-hidden="true" icon="mdi-aspect-ratio" size="16" />
              <span>{{ imageInfo.width }}x{{ imageInfo.height }}</span>
            </span>
            <span class="tpoi-info-item" role="group" title="格式">
              <v-icon aria-hidden="true" icon="mdi-file-image-outline" size="16" />
              <span>{{ format }}</span>
            </span>
          </div>
        </v-menu>
        <button
          v-if="!showOri"
          aria-label="查看原图"
          class="tpoi-tool-btn tg-icon-button"
          title="查看原图"
          type="button"
          @click="showOri = true"
        >
          <v-icon aria-hidden="true">mdi-magnify</v-icon>
        </button>
        <button
          v-else
          aria-label="切换背景色"
          class="tpoi-tool-btn tg-icon-button"
          title="切换背景色"
          type="button"
          @click="setBlackBg"
        >
          <v-icon aria-hidden="true">mdi-format-color-fill</v-icon>
        </button>
        <button
          v-if="showCopy"
          aria-label="复制到剪贴板"
          class="tpoi-tool-btn tg-icon-button"
          title="复制到剪贴板"
          type="button"
          @click="onCopy"
        >
          <v-icon aria-hidden="true">mdi-content-copy</v-icon>
        </button>
        <button
          aria-label="下载到本地"
          class="tpoi-tool-btn tg-icon-button"
          title="下载到本地"
          type="button"
          @click="onDownload"
        >
          <v-icon aria-hidden="true">mdi-download</v-icon>
        </button>
        <button
          aria-label="关闭浮窗"
          class="tpoi-tool-btn tg-icon-button"
          title="关闭浮窗"
          type="button"
          @click="visible = false"
        >
          <v-icon aria-hidden="true">mdi-close</v-icon>
        </button>
      </div>
    </div>
  </TOverlay>
</template>
<script lang="ts" setup>
import TOverlay from "@comp/app/t-overlay.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import { getPostImageDisplayFormat, getPostImageDisplayUrl } from "@utils/bbs/postImage.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import { copyToClipboard, saveBufferFile } from "@utils/share/TGShare.js";
import TGLogger from "@utils/system/TGLogger.js";
import {
  computed,
  nextTick,
  onMounted,
  onUnmounted,
  ref,
  shallowRef,
  type StyleValue,
  useTemplateRef,
  watch,
} from "vue";

import type { TpImage } from "./tp-image.vue";

type TpoImageProps = { image: TpImage };
type VpoiSize = { width: number; height: number };
type VpoiPos = { x: number; y: number };

const BG_LABELS: ReadonlyArray<string> = ["透明", "黑色", "白色"];
const FMT_ARR: ReadonlyArray<string> = ["png", "jpg", "jpeg", "webp"];
const DRAG_THRESHOLD: Readonly<number> = 5;
const MIN_SCALE: Readonly<number> = 0.1;
const MAX_SCALE: Readonly<number> = 10;
const ZOOM_STEP: Readonly<number> = 0.1;
const MAX_FILE_SIZE: Readonly<number> = 80000000;
const SCALE_HINT_DURATION: Readonly<number> = 1500;
const OUTER_CLOSE_DELAY: Readonly<number> = 100;

const props = defineProps<TpoImageProps>();
const visible = defineModel<boolean>();
const localLink = defineModel<string>("link");
const showOri = defineModel<boolean>("ori");
const bgColor = defineModel<string>("bgColor", { default: "transparent" });
const format = defineModel<string>("format", { default: "png" });

let scaleHintTimer: number | null = null;
let scaleHintPending: boolean = false;

const bgMode = ref<number>(0);
const scale = ref<number>(1);
const isDragging = ref<boolean>(false);
const isDragMode = ref<boolean>(false);
const hasDragged = ref<boolean>(false);
const showScaleHint = ref<boolean>(false);
const outerClose = ref<boolean>(true);
const isResetting = ref<boolean>(false);
const fitScale = ref<number>(1);
const containerHeight = ref<string>("");
const containerWidth = ref<string>("");

const buffer = shallowRef<ArrayBuffer | null>(null);
const imgPos = shallowRef<VpoiPos>({ x: 0, y: 0 });
const clickPos = shallowRef<VpoiPos>({ x: 0, y: 0 });
const dragPos = shallowRef<VpoiPos>({ x: 0, y: 0 });
const imgOriSize = shallowRef<VpoiSize>({ width: 0, height: 0 });
const containerEl = useTemplateRef<HTMLDivElement>("VpOiTopRef");
const imgEl = useTemplateRef<HTMLImageElement>("VpOiImgRef");

const imageInfo = computed<TGApp.BBS.Post.Image | NonNullable<TpImage["attributes"]>>(() =>
  typeof props.image.insert.image === "string"
    ? (props.image.attributes ?? imgOriSize.value)
    : props.image.insert.image,
);
const oriLink = computed<string>(() => miniImgUrl());
const showCopy = computed<boolean>(() => FMT_ARR.includes(format.value.toLowerCase()));
const containerStyle = computed<StyleValue>(() => {
  const style: Record<string, string> = {
    overflow: isDragMode.value ? "hidden" : "auto",
  };
  if (containerWidth.value) {
    style.width = containerWidth.value;
  }
  if (containerHeight.value) {
    style.height = containerHeight.value;
  }
  return style;
});

const displayScale = computed<number>(() => (isDragMode.value ? scale.value : fitScale.value));
const imgStyle = computed<StyleValue>(() => {
  if (!isDragMode.value) {
    return {
      display: "block",
      width: "100%",
      height: "auto",
      borderRadius: "4px",
      userSelect: "none",
      cursor: "zoom-in",
    };
  }
  return [
    `transform: translate(${imgPos.value.x}px, ${imgPos.value.y}px) scale(${scale.value});`,
    "transformOrigin: 0 0;",
    `transition: ${isDragging.value ? "none" : "transform 0.3s ease"};`,
    `cursor: ${isDragging.value ? "grabbing" : "grab"};`,
    `width: ${imgOriSize.value.width}px;`,
    `height: ${imgOriSize.value.height}px;`,
    "position: absolute;",
    "left: 0;",
    "top: 0;",
    "border-radius: 4px;",
    "user-select: none;",
  ];
});

watch(
  () => visible.value,
  () => {
    if (visible.value) return;
    if (scaleHintTimer !== null) {
      clearTimeout(scaleHintTimer);
      scaleHintTimer = null;
    }
    scale.value = fitScale.value;
    imgPos.value = { x: 0, y: 0 };
    dragPos.value = { x: 0, y: 0 };
    isDragging.value = false;
    isDragMode.value = false;
    hasDragged.value = false;
    showScaleHint.value = false;
    outerClose.value = true;
    containerWidth.value = "";
    containerHeight.value = "";
  },
);

watch(
  imgEl,
  (element, _, onCleanup) => {
    if (!element) return;
    const observer = new ResizeObserver(syncFitScale);
    observer.observe(element);
    onCleanup(() => observer.disconnect());
  },
  { flush: "post" },
);

onMounted(() => {
  document.addEventListener("mouseup", onDocumentMouseUp);
});

onUnmounted(() => {
  document.removeEventListener("mouseup", onDocumentMouseUp);
  if (scaleHintTimer !== null) {
    clearTimeout(scaleHintTimer);
    scaleHintTimer = null;
  }
});

function getImgOriSize(): VpoiSize {
  if (typeof props.image.insert.image !== "string") {
    return {
      width: props.image.insert.image.width ?? 0,
      height: props.image.insert.image.height ?? 0,
    };
  }
  if (props.image.attributes?.width && props.image.attributes?.height) {
    return {
      width: props.image.attributes.width,
      height: props.image.attributes.height,
    };
  }
  if (imgEl.value) {
    return { width: imgEl.value.naturalWidth, height: imgEl.value.naturalHeight };
  }
  return { width: 0, height: 0 };
}

function onImgLoad(): void {
  const size = getImgOriSize();
  imgOriSize.value = size;
  if (size.width > 0 && containerEl.value) {
    syncFitScale();
    scale.value = isDragMode.value ? containerEl.value.clientWidth / size.width : fitScale.value;
    imgPos.value = { x: 0, y: 0 };
  }
}

function syncFitScale(): void {
  const width = imgEl.value?.clientWidth ?? 0;
  const originalWidth = imgOriSize.value.width;
  if (!isDragMode.value && width > 0 && originalWidth > 0) {
    fitScale.value = width / originalWidth;
  }
}

function miniImgUrl(): string {
  const url =
    typeof props.image.insert.image === "string"
      ? props.image.insert.image
      : props.image.insert.image.url;
  return getPostImageDisplayUrl(url)?.href ?? url;
}

function triggerScaleHint(): void {
  showScaleHint.value = true;
  if (!scaleHintPending) {
    scaleHintPending = true;
    if (scaleHintTimer !== null) {
      clearTimeout(scaleHintTimer);
    }
    scaleHintTimer = window.setTimeout(() => {
      showScaleHint.value = false;
      scaleHintTimer = null;
      scaleHintPending = false;
    }, SCALE_HINT_DURATION);
  }
}

function easeOutCubic(t: number): number {
  return 1 - Math.pow(1 - t, 3);
}

async function resetTransform(): Promise<void> {
  if (isResetting.value) return;
  if (!containerEl.value || !imgEl.value || imgOriSize.value.width === 0) {
    isDragMode.value = false;
    return;
  }
  isResetting.value = true;
  const fitS = fitScale.value;
  hasDragged.value = false;
  triggerScaleHint();
  const startScale = scale.value;
  const visibleTopImgCoord = -imgPos.value.y / startScale;
  const duration = 300;
  const startTime = performance.now();
  isDragging.value = true;
  await new Promise<void>((resolve) => {
    const animate = (currentTime: number): void => {
      const elapsed = currentTime - startTime;
      const progress = Math.min(elapsed / duration, 1);
      const eased = easeOutCubic(progress);
      const currentScale = startScale + (fitS - startScale) * eased;
      const currentY = -visibleTopImgCoord * currentScale;
      if (imgEl.value) {
        imgEl.value.style.transform = `translate(0px, ${currentY}px) scale(${currentScale})`;
      }
      if (progress < 1) {
        requestAnimationFrame(animate);
      } else {
        resolve();
      }
    };
    requestAnimationFrame(animate);
  });
  isDragging.value = false;
  isDragMode.value = false;
  isResetting.value = false;
  containerWidth.value = "";
  containerHeight.value = "";
  scale.value = fitScale.value;
  imgPos.value = { x: 0, y: 0 };
  await nextTick();
  syncFitScale();
  if (containerEl.value) {
    containerEl.value.scrollTop = visibleTopImgCoord * fitScale.value;
  }
}

function enterDragMode(event?: MouseEvent): void {
  if (!containerEl.value || !imgEl.value || imgOriSize.value.width === 0 || isResetting.value)
    return;
  const iRectBefore = imgEl.value.getBoundingClientRect();
  const cRect = containerEl.value.getBoundingClientRect();
  const { offsetWidth, offsetHeight, scrollTop } = containerEl.value;
  syncFitScale();
  const currentScale = fitScale.value;
  containerWidth.value = `${offsetWidth}px`;
  containerHeight.value = `${offsetHeight}px`;
  isDragMode.value = true;
  scale.value = currentScale;
  nextTick(() => {
    if (!imgEl.value || !containerEl.value) return;
    containerEl.value.scrollTop = 0;
    imgPos.value = { x: 0, y: -scrollTop };
    if (event && iRectBefore.width > 0 && iRectBefore.height > 0) {
      const imgX =
        ((event.clientX - iRectBefore.left) / iRectBefore.width) * imgOriSize.value.width;
      const imgY =
        ((event.clientY - iRectBefore.top) / iRectBefore.height) * imgOriSize.value.height;
      const cMouseX =
        ((event.clientX - cRect.left) * offsetWidth) / cRect.width - containerEl.value.clientLeft;
      const cMouseY =
        ((event.clientY - cRect.top) * offsetHeight) / cRect.height - containerEl.value.clientTop;
      isDragging.value = true;
      imgPos.value = {
        x: cMouseX - imgX,
        y: cMouseY - imgY,
      };
      requestAnimationFrame(() => {
        isDragging.value = false;
        scale.value = 1;
        triggerScaleHint();
      });
    } else {
      scale.value = 1;
      triggerScaleHint();
    }
  });
}

function handleClick(event?: MouseEvent): void {
  if (hasDragged.value) return;
  if (!isDragMode.value) {
    enterDragMode(event);
  } else {
    resetTransform();
  }
}

function onBoxClick(event: MouseEvent): void {
  if (event.button !== 0) return;
  handleClick(event);
}

function onBoxMouseDown(event: MouseEvent): void {
  outerClose.value = false;
  clickPos.value = { x: event.clientX, y: event.clientY };
  if (isDragMode.value) {
    dragPos.value = { x: imgPos.value.x, y: imgPos.value.y };
    isDragging.value = true;
    hasDragged.value = false;
  } else {
    hasDragged.value = false;
  }
}

function handleMouseMove(event: MouseEvent): void {
  if (!isDragging.value && !isDragMode.value) {
    const dx = event.clientX - clickPos.value.x;
    const dy = event.clientY - clickPos.value.y;
    if (Math.abs(dx) > DRAG_THRESHOLD || Math.abs(dy) > DRAG_THRESHOLD) {
      hasDragged.value = true;
    }
    return;
  }
  if (!isDragMode.value || !isDragging.value) return;
  const dx = event.clientX - clickPos.value.x;
  const dy = event.clientY - clickPos.value.y;
  if (Math.abs(dx) > DRAG_THRESHOLD || Math.abs(dy) > DRAG_THRESHOLD) {
    hasDragged.value = true;
  }
  imgPos.value = { x: dragPos.value.x + dx, y: dragPos.value.y + dy };
}

function onBoxMouseMove(event: MouseEvent): void {
  handleMouseMove(event);
}

function onDocumentMouseUp(): void {
  if (isDragging.value) {
    isDragging.value = false;
  }
  setTimeout(() => {
    outerClose.value = true;
  }, OUTER_CLOSE_DELAY);
}

function onBoxMouseUp(): void {
  if (isDragging.value) {
    isDragging.value = false;
    if (hasDragged.value) {
      setTimeout(() => {
        outerClose.value = true;
      }, 100);
    }
  }
}

async function onImgClick(event: MouseEvent): Promise<void> {
  event.stopPropagation();
  if (event.button !== 0) return;
  const wasDragging = isDragging.value;
  if (!isDragMode.value) {
    if (wasDragging) return;
    if (hasDragged.value) {
      hasDragged.value = false;
      return;
    }
    enterDragMode(event);
  } else if (!hasDragged.value && !wasDragging) {
    await resetTransform();
  }
  hasDragged.value = false;
}

async function onImgMouseDown(event: MouseEvent): Promise<void> {
  event.stopPropagation();
  clickPos.value = { x: event.clientX, y: event.clientY };
  if (isDragMode.value) {
    event.preventDefault();
    dragPos.value = { x: imgPos.value.x, y: imgPos.value.y };
    isDragging.value = true;
    hasDragged.value = false;
  } else {
    hasDragged.value = false;
  }
  outerClose.value = false;
}

function onImgMouseMove(event: MouseEvent): void {
  if (isDragMode.value && isDragging.value) {
    event.preventDefault();
  }
  handleMouseMove(event);
}

function onImgMouseUp(event: MouseEvent): void {
  if (!isDragging.value) return;
  event.stopPropagation();
  isDragging.value = false;
  if (hasDragged.value) {
    setTimeout(() => {
      outerClose.value = true;
    }, OUTER_CLOSE_DELAY);
  }
}

function onWheel(event: WheelEvent): void {
  if (!isDragMode.value) return;
  event.preventDefault();
  const delta = event.deltaY > 0 ? -ZOOM_STEP : ZOOM_STEP;
  const newScale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale.value + delta));
  if (newScale !== scale.value) {
    const cRect = containerEl.value?.getBoundingClientRect();
    if (!cRect || !containerEl.value) return;
    const borderLeft = containerEl.value.clientLeft;
    const borderTop = containerEl.value.clientTop;
    const cMouseX = event.clientX - cRect.left - borderLeft;
    const cMouseY = event.clientY - cRect.top - borderTop;
    const imgX = (cMouseX - imgPos.value.x) / scale.value;
    const imgY = (cMouseY - imgPos.value.y) / scale.value;
    imgPos.value = {
      x: cMouseX - imgX * newScale,
      y: cMouseY - imgY * newScale,
    };
    scale.value = newScale;
    triggerScaleHint();
  }
}

function setBlackBg(): void {
  bgMode.value = (bgMode.value + 1) % 3;
  showSnackbar.success(`背景已切换为${BG_LABELS[bgMode.value]}`);
  bgColor.value = bgMode.value === 0 ? "transparent" : bgMode.value === 1 ? "black" : "white";
}

async function loadImageBuffer(): Promise<void> {
  if (buffer.value !== null) return;
  try {
    buffer.value = await TGHttps.buffer(oriLink.value);
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取图像Buffer失败：${errMsg}`);
    await TGLogger.Error(`[VpOverlayImage][loadImageBuffer] 获取图像Buffer失败：${oriLink.value}`);
    await TGLogger.Error(`[VpOverlayImage][loadImageBuffer] ${e}`);
  }
}

async function onCopy(): Promise<void> {
  if (!showOri.value) {
    showOri.value = true;
    await nextTick();
  }
  await showLoading.start("正在复制图片到剪贴板");
  try {
    await loadImageBuffer();
    if (buffer.value === null) return;
    const size = fmtUtil.size(buffer.value.byteLength);
    await copyToClipboard(buffer.value);
    showSnackbar.success(`图片已复制到剪贴板，大小：${size}`);
  } catch (error) {
    showSnackbar.error(`复制图片失败：${TGHttps.getErrMsg(error)}`);
    await TGLogger.Error(`[VpOverlayImage][onCopy] 复制图片失败：${error}`);
  } finally {
    await showLoading.end();
  }
}

async function onDownload(): Promise<void> {
  if (!showOri.value) {
    showOri.value = true;
    await nextTick();
  }
  await showLoading.start("正在下载图片到本地", oriLink.value);
  await loadImageBuffer();
  if (buffer.value === null) {
    await showLoading.end();
    return;
  }
  if (buffer.value.byteLength > MAX_FILE_SIZE) {
    await showLoading.end();
    showSnackbar.warn("图片过大，无法下载到本地");
    return;
  }
  let fileName = oriLink.value.split("/").pop()?.split(".")[0];
  if (fileName === undefined) fileName = Date.now().toString();
  await saveBufferFile(buffer.value, fileName, getPostImageDisplayFormat(oriLink.value));
  await showLoading.end();
}
</script>
<style lang="scss" scoped>
@media (prefers-reduced-motion: reduce) {
  .tpoi-box,
  .tpoi-scale-hint {
    transition: none;
  }
}

.tpoi-box {
  position: relative;
  display: flex;
  max-width: 80vw;
  max-height: 90%;
  flex-direction: column;
  align-items: center;
  justify-content: flex-start;
  row-gap: 12px;
  transition:
    transform var(--motion-duration-normal) var(--motion-ease-standard),
    opacity var(--motion-duration-normal) var(--motion-ease-standard);
}

.tpoi-top {
  position: relative;
  overflow: hidden;
  width: 100%;
  max-width: 100%;
  max-height: 70%;
  box-sizing: border-box;
  border: 1px solid var(--tgc-od-white);
  border-radius: 4px;
  background: v-bind(bgColor); /* stylelint-disable-line value-keyword-case */
  user-select: none;
}

.tpoi-top img {
  border-radius: 4px;
  user-select: none;
}

.tpoi-tools,
.tpoi-info {
  display: flex;
  padding: 4px;
  border: 1px solid var(--tgc-od-white);
  border-radius: 4px;
  background-color: var(--common-shadow-2);
  color: var(--tgc-white-1);
}

.tpoi-tools {
  align-items: center;
  gap: 4px;
}

.tpoi-zoom {
  display: flex;
  min-width: 88px;
  align-items: center;
  justify-content: center;
  padding: 0 8px;
  border-right: 1px solid var(--tgc-od-white);
  font-size: 14px;
  font-variant-numeric: tabular-nums;
  gap: 4px;
  line-height: 20px;
  white-space: nowrap;
}

.tpoi-info {
  flex-direction: column;
  padding: 8px;
  -webkit-backdrop-filter: blur(12px) brightness(0.32);
  backdrop-filter: blur(12px) brightness(0.32);
  font-size: 14px;
  line-height: 20px;
}

.tpoi-info-item {
  display: flex;
  align-items: center;
  padding: 2px 4px;
  gap: 8px;
  white-space: nowrap;
}

.tpoi-tool-btn {
  width: 36px;
  height: 36px;

  &:hover,
  &[aria-expanded="true"] {
    background-color: #ffffff29;
  }

  &:active {
    background-color: #ffffff3d;
  }

  &:focus-visible {
    outline: 2px solid currentcolor;
    outline-offset: -2px;
  }
}

.tpoi-zoom :deep(.v-icon),
.tpoi-tool-btn :deep(.v-icon),
.tpoi-info-item :deep(.v-icon) {
  pointer-events: none;
}

.tpoi-scale-hint {
  position: absolute;
  z-index: 10;
  top: 50%;
  left: 50%;
  padding: 8px 16px;
  border-radius: 4px;
  background: #000000b3;
  color: #ffffffff;
  font-size: 18px;
  font-weight: bold;
  pointer-events: none;
  transform: translate(-50%, -50%);
  transition: opacity var(--motion-duration-normal) var(--motion-ease-standard);

  &.hide {
    opacity: 0;
  }

  &.show {
    opacity: 1;
  }
}
</style>
