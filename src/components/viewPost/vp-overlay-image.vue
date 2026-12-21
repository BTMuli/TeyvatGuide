<!-- 图片浮窗 -->
<template>
  <TOverlay
    v-model="visible"
    :outerClose="outerClose"
    blurVal="10px"
    leftOffset="auto"
    motion="fluent"
  >
    <div class="tpoi-box">
      <div
        ref="VpOiTopRef"
        :class="{ 'is-zoomed': isDragMode }"
        class="tpoi-top"
        @click="onBoxClick"
        @mousedown="onBoxMouseDown"
        @mousemove="onBoxMouseMove"
        @mouseup="onBoxMouseUp"
        @wheel="onWheel"
      >
        <img
          v-if="displayLink"
          :key="displayLink"
          ref="VpOiImgRef"
          :class="{ 'is-dragging': isDragging, 'is-loading': showThumbnail }"
          :draggable="false"
          :src="displayLink"
          :style="imgStyle"
          alt="图片"
          decoding="async"
          @click="onImgClick"
          @error="onImgError"
          @load="onImgLoad"
          @mousedown="onImgMouseDown"
          @mousemove="onImgMouseMove"
          @mouseup="onImgMouseUp"
        />
        <Transition :css="thumbnailState === 'ready'" name="tpoi-preview">
          <img
            v-if="showThumbnail"
            :key="thumbnail"
            :class="{ 'is-loading': thumbnailState !== 'ready' }"
            :draggable="false"
            :src="thumbnail"
            :style="thumbnailStyle"
            alt=""
            class="tpoi-preview"
            @click.stop
            @error="thumbnailState = 'failed'"
            @load="onThumbnailLoad"
          />
        </Transition>
      </div>
      <div :class="showScaleHint ? 'show' : 'hide'" class="tpoi-scale-hint">
        {{ Math.round(displayScale * 100) }}%
      </div>
      <div class="tpoi-tools">
        <span class="tpoi-zoom" role="group" title="缩放">
          <v-progress-circular
            v-if="imageLoading"
            aria-label="图片加载中"
            indeterminate
            size="16"
            tag="span"
            width="2"
          />
          <v-icon v-else aria-hidden="true" icon="mdi-magnify" size="16" />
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

/** 图片浮窗属性。 @since Beta v0.14.4 */
type TpoImageProps = { image: TpImage; thumbnail?: string };
type VpoiSize = { width: number; height: number };
type VpoiPos = { x: number; y: number };

const BG_LABELS: ReadonlyArray<string> = ["透明", "黑色", "白色"];
const FMT_ARR: ReadonlyArray<string> = ["png", "jpg", "jpeg", "webp"];
const DRAG_THRESHOLD: Readonly<number> = 5;
const FIT_GAP: Readonly<number> = 16;
const FIT_LIMIT = `calc(100% - ${FIT_GAP * 2}px)`;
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
const imageLoading = ref<boolean>(true);
const imageFailed = ref<boolean>(false);
const thumbnailState = ref<"loading" | "ready" | "failed">("loading");
const displayLink = computed<string | undefined>(() =>
  imageFailed.value ? props.thumbnail : localLink.value,
);
const showThumbnail = computed<boolean>(
  () =>
    !!props.thumbnail &&
    props.thumbnail !== displayLink.value &&
    thumbnailState.value !== "failed" &&
    imageLoading.value,
);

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

const displayScale = computed<number>(() => (isDragMode.value ? scale.value : fitScale.value));
const imgStyle = computed<StyleValue>(() => {
  if (!isDragMode.value) return { maxWidth: FIT_LIMIT, maxHeight: FIT_LIMIT };
  return {
    transform: `translate(${imgPos.value.x}px, ${imgPos.value.y}px) scale(${scale.value})`,
    width: `${imgOriSize.value.width}px`,
    height: `${imgOriSize.value.height}px`,
  };
});
const thumbnailStyle = computed<StyleValue>(() => {
  if (isDragMode.value) return imgStyle.value;
  const { width, height } = imageInfo.value;
  return {
    width: width ? `min(${width}px, ${FIT_LIMIT})` : FIT_LIMIT,
    height: height ? `min(${height}px, ${FIT_LIMIT})` : FIT_LIMIT,
  };
});

watch([visible, () => props.thumbnail], () => {
  if (visible.value) thumbnailState.value = "loading";
});

watch([visible, localLink], () => {
  if (!visible.value) return;
  imageLoading.value = true;
  imageFailed.value = false;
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
  },
);

watch(
  containerEl,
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

function onThumbnailLoad(): void {
  if (!imgEl.value?.complete) thumbnailState.value = "ready";
}

async function onImgLoad(event: Event): Promise<void> {
  const img = imgEl.value;
  if (!img || img !== event.currentTarget) return;
  if (thumbnailState.value === "ready") {
    // 部分格式即使能显示也可能拒绝 decode，仍以 load 成功为准。
    await img.decode().catch(() => undefined);
    if (img !== imgEl.value) return;
  }
  imgOriSize.value = getImgOriSize();
  syncFitScale();
  imageLoading.value = false;
}

function onImgError(event: Event): void {
  if (event.currentTarget !== imgEl.value || !visible.value) return;
  if (showThumbnail.value) {
    imageFailed.value = true;
    showSnackbar.warn("原图加载失败，已显示缩略图");
  } else {
    imageLoading.value = false;
    showSnackbar.error("图片加载失败");
  }
}

function syncFitScale(): void {
  const container = containerEl.value;
  const img = imgEl.value;
  const { width, height } = imgOriSize.value;
  if (!container || !img?.naturalWidth || !width || !height) return;
  fitScale.value = Math.min(
    (container.clientWidth - FIT_GAP * 2) / width,
    (container.clientHeight - FIT_GAP * 2) / height,
    img.naturalWidth / width,
  );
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
  syncFitScale();
  const fitS = fitScale.value;
  const targetX = (containerEl.value.clientWidth - imgOriSize.value.width * fitS) / 2;
  const targetY = (containerEl.value.clientHeight - imgOriSize.value.height * fitS) / 2;
  hasDragged.value = false;
  triggerScaleHint();
  const startScale = scale.value;
  const startPos = imgPos.value;
  const duration = window.matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 300;
  const startTime = performance.now();
  isDragging.value = true;
  await new Promise<void>((resolve) => {
    const animate = (currentTime: number): void => {
      const elapsed = currentTime - startTime;
      const progress = duration ? Math.min(elapsed / duration, 1) : 1;
      const eased = easeOutCubic(progress);
      const currentScale = startScale + (fitS - startScale) * eased;
      const currentX = startPos.x + (targetX - startPos.x) * eased;
      const currentY = startPos.y + (targetY - startPos.y) * eased;
      if (imgEl.value) {
        imgEl.value.style.transform = `translate(${currentX}px, ${currentY}px) scale(${currentScale})`;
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
  scale.value = fitScale.value;
  imgPos.value = { x: 0, y: 0 };
}

function enterDragMode(event: MouseEvent): void {
  const container = containerEl.value;
  const img = imgEl.value;
  if (!container || !img || !imgOriSize.value.width || isResetting.value) return;
  const rect = container.getBoundingClientRect();
  const mouseX = ((event.clientX - rect.left) * container.offsetWidth) / rect.width;
  const mouseY = ((event.clientY - rect.top) * container.offsetHeight) / rect.height;
  syncFitScale();
  imgPos.value = { x: img.offsetLeft, y: img.offsetTop };
  const imgRect = img.getBoundingClientRect();
  const imgX = ((event.clientX - imgRect.left) / imgRect.width) * imgOriSize.value.width;
  const imgY = ((event.clientY - imgRect.top) / imgRect.height) * imgOriSize.value.height;
  scale.value = fitScale.value;
  isDragMode.value = true;
  isDragging.value = true;
  requestAnimationFrame(() => {
    isDragging.value = false;
    imgPos.value = { x: mouseX - imgX, y: mouseY - imgY };
    scale.value = 1;
    triggerScaleHint();
  });
}

function onBoxClick(event: MouseEvent): void {
  if (event.button !== 0 || hasDragged.value) return;
  if (isDragMode.value) {
    resetTransform();
  } else {
    visible.value = false;
  }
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
.tpoi-box {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  justify-content: center;
}

.tpoi-top {
  position: absolute;
  display: flex;
  overflow: clip;
  flex-direction: column;
  background: v-bind(bgColor); /* stylelint-disable-line value-keyword-case */
  inset: 0;
  user-select: none;

  img {
    flex: none;
    margin: auto;
    cursor: zoom-in;

    &.is-loading {
      visibility: hidden;
    }
  }

  .tpoi-preview {
    position: absolute;
    cursor: progress;
    inset: 0;
    object-fit: contain;
  }

  .tpoi-preview-leave-active {
    pointer-events: none;
    transition: opacity var(--motion-duration-normal) var(--motion-ease-standard);
  }

  .tpoi-preview-leave-to {
    opacity: 0;
  }

  &.is-zoomed img {
    position: absolute;
    top: 0;
    left: 0;
    max-width: none;
    margin: 0;
    cursor: grab;
    transform-origin: 0 0;

    &:not(.tpoi-preview) {
      transition: transform var(--motion-duration-normal) var(--motion-ease-standard);
    }

    &.is-dragging {
      cursor: grabbing;
      transition: none;
    }
  }
}

.tpoi-tools,
.tpoi-info {
  display: flex;
  padding: 4px;
  border: 1px solid #ffffff33;
  border-radius: 8px;
  -webkit-backdrop-filter: blur(12px);
  backdrop-filter: blur(12px);
  box-shadow: 0 4px 16px #00000033;
  color: var(--tgc-white-1);
}

.tpoi-tools {
  position: absolute;
  z-index: 1;
  bottom: 16px;
  align-items: center;
  background-color: #3e4046bf;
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
  background-color: #202020e0;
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

@media (prefers-reduced-motion: reduce) {
  .tpoi-zoom :deep(.v-progress-circular > svg),
  .tpoi-zoom :deep(.v-progress-circular__overlay) {
    animation: none;
  }

  .tpoi-top .tpoi-preview-leave-active,
  .tpoi-top.is-zoomed img:not(.tpoi-preview),
  .tpoi-scale-hint {
    transition: none;
  }
}
</style>
