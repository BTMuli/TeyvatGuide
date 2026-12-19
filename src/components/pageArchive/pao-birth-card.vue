<!-- 留影叙佳期浮窗 -->
<template>
  <TOverlay v-model="visible" blur-val="5px" motion="fluent">
    <div class="pao-bc-container">
      <slot name="left"></slot>
      <Transition mode="out-in" name="pao-card">
        <div v-if="props.data" :key="props.data.op_id" class="pao-bc-main">
          <div class="pao-bc-cover">
            <TMiImg
              v-if="curScene"
              v-show="showText"
              :ori="true"
              :src="curScene.bg"
              alt="顶部图像"
            />
            <TMiImg
              v-show="!(showText && curScene)"
              :ori="true"
              :src="props.data.take_picture[Number(props.choice)]"
              alt="顶部图像"
            />
          </div>
          <Transition name="pao-comments">
            <div v-if="curScene" v-show="showText" class="pao-bc-comments">
              <div v-for="item in curScene.comments" :key="item.key" class="pao-bc-comment">
                <div v-if="item.img && item.img !== ''" :title="item.role" class="pao-bcc-icon">
                  <template v-if="item.role === '旅行者'">
                    <TMiImg
                      :ori="true"
                      :src="props.choice ? item.img : (item.img2 ?? '')"
                      alt="对白头像"
                    />
                  </template>
                  <TMiImg v-else :ori="true" :src="item.img" alt="对白头像" />
                </div>
                <div :class="item.img ? 'pao-bcc-text' : 'pao-bcc-quote'">
                  {{ item.img ? "" : item.role === "" ? "" : `${item.role}：` }}{{ item.text }}
                </div>
              </div>
            </div>
          </Transition>
          <div class="pao-bc-top-tools">
            <button
              aria-label="复制到剪贴板"
              class="pao-tool-btn tg-icon-button"
              title="复制到剪贴板"
              type="button"
              @click="onCopy"
            >
              <v-icon aria-hidden="true">mdi-content-copy</v-icon>
            </button>
            <button
              aria-label="下载到本地"
              class="pao-tool-btn tg-icon-button"
              title="下载到本地"
              type="button"
              @click="onDownload"
            >
              <v-icon aria-hidden="true">mdi-download</v-icon>
            </button>
            <button
              v-if="showText && birthScenes && birthScenes.length > 1"
              aria-label="上一幕"
              class="pao-tool-btn tg-icon-button"
              title="上一幕"
              type="button"
              @click="switchScene(false)"
            >
              <v-icon aria-hidden="true">mdi-arrow-left</v-icon>
            </button>
            <button
              :aria-label="showText ? '隐藏对白' : '显示对白'"
              :aria-pressed="showText"
              :title="showText ? '隐藏对白' : '显示对白'"
              class="pao-tool-btn tg-icon-button"
              type="button"
              @click="showComments()"
            >
              <v-icon aria-hidden="true">{{ showText ? "mdi-eye-off" : "mdi-eye" }}</v-icon>
            </button>
            <button
              v-if="showText && birthScenes && birthScenes.length > 1"
              aria-label="下一幕"
              class="pao-tool-btn tg-icon-button"
              title="下一幕"
              type="button"
              @click="switchScene(true)"
            >
              <v-icon aria-hidden="true">mdi-arrow-right</v-icon>
            </button>
          </div>
        </div>
      </Transition>
      <div v-if="props.data" class="pao-bc-info">
        <span class="pao-bci-title">
          {{ props.data.role_name }} {{ props.data.year }}/{{ props.data.birthday }}
        </span>
        <span class="pao-bci-desc">{{ props.data.word_text }}</span>
      </div>
      <slot name="right"></slot>
    </div>
  </TOverlay>
</template>
<script lang="ts" setup>
import TMiImg from "@comp/app/t-mi-img.vue";
import TOverlay from "@comp/app/t-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import { fetch } from "@tauri-apps/plugin-http";
import fmtUtil from "@utils/display/fmtUtil.js";
import { parseBirthGal, parseBirthSrc } from "@utils/game/birthParser.js";
import TGHttps from "@utils/network/TGHttps.js";
import { copyToClipboard, saveBufferFile } from "@utils/share/TGShare.js";
import TGLogger from "@utils/system/TGLogger.js";
import { computed, onMounted, ref, shallowRef, watch } from "vue";

type ToArcBirthProps = { data?: TGApp.Archive.Birth.DrawItem; choice: boolean };

const props = defineProps<ToArcBirthProps>();
const visible = defineModel<boolean>();
const showText = ref<boolean>(false);
const isLoad = ref<boolean>(false);
const sceneIdx = ref<number>(0);
const buffer = shallowRef<ArrayBuffer | null>(null);
const birthSrc = shallowRef<TGApp.Archive.Birth.GalSrcFull | null>(null);
const birthScenes = shallowRef<TGApp.Archive.Birth.GalScenes>([]);
const curScene = computed<TGApp.Archive.Birth.GalScriptScene | undefined>(
  () => birthScenes.value[sceneIdx.value],
);

onMounted(async () => await clearData());
watch(
  () => props.data,
  async () => await clearData(),
);
watch(
  () => showText.value,
  async () => {
    if (showText.value && !isLoad.value) await loadText();
  },
);

async function clearData(): Promise<void> {
  buffer.value = null;
  isLoad.value = false;
  birthSrc.value = null;
  birthScenes.value = [];
  sceneIdx.value = 0;
  if (showText.value) await loadText();
}

async function loadImageBuffer(): Promise<void> {
  if (buffer.value !== null || !props.data) return;
  const imageUrl = props.data.take_picture[Number(props.choice)];
  try {
    buffer.value = await TGHttps.buffer(imageUrl);
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取图像Buffer失败：${errMsg}`);
    await TGLogger.Error(`[PaoBirthCard][loadImageBuffer] 获取图像Buffer失败：${imageUrl}`);
    await TGLogger.Error(`[PaoBirthCard][loadImageBuffer] ${e}`);
  }
}

async function onCopy(): Promise<void> {
  if (!props.data) return;
  await loadImageBuffer();
  if (buffer.value === null) return;
  const size = fmtUtil.size(buffer.value.byteLength);
  try {
    await copyToClipboard(buffer.value);
    showSnackbar.success(`图片已复制到剪贴板，大小：${size}`);
  } catch (error) {
    showSnackbar.error(`复制图片失败：${TGHttps.getErrMsg(error)}`);
    await TGLogger.Error(`[PaoBirthCard][onCopy] 复制图片失败：${error}`);
  }
}

async function onDownload(): Promise<void> {
  if (!props.data) return;
  await loadImageBuffer();
  if (buffer.value === null) return;
  await saveBufferFile(buffer.value, Date.now().toString());
}

function showComments(): void {
  showText.value = !showText.value;
}

function switchScene(isNext: boolean): void {
  if (sceneIdx.value < birthScenes.value.length - 1 && isNext) {
    sceneIdx.value++;
  } else if (sceneIdx.value > 0 && !isNext) {
    sceneIdx.value--;
  }
}

async function loadText(): Promise<void> {
  if (!props.data || isLoad.value) return;
  birthSrc.value = null;
  birthScenes.value = [];
  birthSrc.value = await loadXmlSrc(props.data.gal_resource);
  birthScenes.value = await loadXmlGal(props.data.gal_xml);
  sceneIdx.value = 0;
  isLoad.value = true;
}

async function loadXmlSrc(link: string): Promise<TGApp.Archive.Birth.GalSrcFull> {
  console.log("srcLink", link);
  const srcResp = await fetch(link, {
    method: "GET",
    headers: { "Content-Type": "text/xml" },
  });
  const srcRes = await srcResp.text();
  return parseBirthSrc(new DOMParser().parseFromString(srcRes, "text/xml"));
}

async function loadXmlGal(link: string): Promise<TGApp.Archive.Birth.GalScenes> {
  console.log("sceneLink", link);
  const galResp = await fetch(link, {
    method: "GET",
    headers: { "Content-Type": "text/xml" },
  });
  const galRes = await galResp.text();
  return parseBirthGal(new DOMParser().parseFromString(galRes, "text/xml"), birthSrc.value!);
}
</script>
<style lang="scss" scoped>
.pao-bc-container {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 16px;
}

.pao-bc-main {
  position: relative;
  display: flex;
  overflow: hidden;
  width: 50vw;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  aspect-ratio: 125 / 54;
  background: var(--app-page-bg);
}

.pao-bc-cover {
  position: relative;
  z-index: 0;
  display: flex;
  width: 100%;
  height: 100%;
  align-items: center;
  justify-content: center;

  img {
    width: 100%;
    height: 100%;
  }
}

.pao-bc-comments {
  position: absolute;
  z-index: 1;
  bottom: 0;
  left: 0;
  display: flex;
  width: 100%;
  height: 100%;
  max-height: 100%;
  box-sizing: border-box;
  flex-direction: column;
  align-items: flex-start;
  justify-content: flex-start;
  padding: 8px;
  border-radius: 4px;
  -webkit-backdrop-filter: blur(2px);
  backdrop-filter: blur(2px);
  background: var(--common-shadow-t-2);
  color: var(--box-text-1);
  overflow-y: auto;
  row-gap: 4px;
}

.pao-bc-comment {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: flex-start;
  column-gap: 4px;
}

.pao-bcc-icon {
  position: relative;
  width: 64px;
  flex-shrink: 0;

  img {
    width: 100%;
  }
}

.pao-bcc-text {
  font-size: 18px;
  text-shadow: 0 0 2px var(--common-shadow-t-8);
  word-break: break-all;
}

.pao-bcc-quote {
  position: relative;
  width: 100%;
  box-sizing: border-box;
  padding: 0 64px;
  font-size: 16px;
  font-style: italic;
  opacity: 0.8;
  text-align: center;
  text-decoration: underline;
  text-shadow: 0 0 2px var(--common-shadow-t-8);
  text-underline-offset: 4px;
}

.pao-bc-top-tools {
  position: absolute;
  z-index: 2;
  right: 0;
  bottom: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 4px;
  -webkit-backdrop-filter: blur(2px);
  backdrop-filter: blur(2px);
  background-color: var(--common-shadow-t-2);
  border-bottom-right-radius: 4px;
  border-top-left-radius: 4px;
  gap: 4px;
}

.pao-tool-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 4px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  cursor: pointer;
  transition: background-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    background: var(--common-shadow-t-1);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.pao-card-enter-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-decelerate),
    transform var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.pao-card-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.pao-card-enter-from,
.pao-card-leave-to {
  opacity: 0;
  transform: scale(0.98);
}

.pao-comments-enter-active,
.pao-comments-leave-active {
  transition: opacity var(--motion-duration-fast) var(--motion-ease-standard);
}

.pao-comments-enter-from,
.pao-comments-leave-to {
  opacity: 0;
}

.pao-bc-info {
  position: absolute;
  z-index: 1;
  top: calc(50vw * 54 / 125 + 24px);
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
}

.pao-bci-title {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--tgc-od-orange);
  column-gap: 8px;
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
}

.pao-bci-desc {
  position: relative;
  width: fit-content;
  color: var(--tgc-od-red);
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  text-align: center;
}

@media (prefers-reduced-motion: reduce) {
  .pao-card-enter-active,
  .pao-card-leave-active,
  .pao-comments-enter-active,
  .pao-comments-leave-active,
  .pao-tool-btn {
    transition: none;
  }

  .pao-card-enter-from,
  .pao-card-leave-to {
    transform: none;
  }
}
</style>
