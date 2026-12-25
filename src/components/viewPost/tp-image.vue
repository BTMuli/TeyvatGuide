<!-- TODO: 链接处理重构 -->
<template>
  <div v-if="localUrl !== undefined" class="tp-image-box">
    <img :alt="oriUrl" :src="localUrl" :title="getImageTitle()" @click="showOverlay = true" />
    <div
      v-if="!showOri"
      class="act"
      data-html2canvas-ignore
      title="查看原图"
      @click.stop="showOri = true"
    >
      <v-icon color="white" size="16">mdi-magnify</v-icon>
    </div>
  </div>
  <div v-else :title="oriUrl" class="tp-image-load">
    <v-progress-circular :indeterminate="true" color="blue" size="small" />
    <span>加载中...</span>
  </div>
  <Teleport :disabled="!inReply" to="body">
    <VpOverlayImage
      v-model="showOverlay"
      v-model:bgColor="bgColor"
      v-model:format="imgExt"
      v-model:ori="showOri"
      :image="props.data"
      :link="showOri ? originalUrl : localUrl"
      :style="inReply ? 'z-index: calc(var(--tgi-loading) - 1)' : undefined"
      :thumbnail="showOri ? thumbnailUrl : undefined"
    />
  </Teleport>
</template>
<script lang="ts" setup>
import showLoading from "@comp/func/loading.js";
import { replyInteractionKey } from "@hooks/useReplyInteraction.js";
import useAppStore from "@store/app.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { storeToRefs } from "pinia";
import { computed, inject, onMounted, ref, watch } from "vue";

import VpOverlayImage from "./vp-overlay-image.vue";

import useImageObjectUrl from "@/hooks/useImageObjectUrl.js";

export type TpImage = {
  insert: { image: string | TGApp.BBS.Post.Image };
  attributes?: {
    width: number;
    height: number;
    size?: number;
    ext?: "png" | "jpg"; // 待补充
    align?: "center"; // 待补充
  };
};
type TpImageProps = { data: TpImage };

const appStore = useAppStore();
const { imageQualityPercent } = storeToRefs(appStore);
const props = defineProps<TpImageProps>();
const inReply = inject(replyInteractionKey, undefined) !== undefined;
const showOverlay = ref<boolean>(false);

const thumbnail = useImageObjectUrl();
const original = useImageObjectUrl();
const thumbnailUrl = thumbnail.url;
const originalUrl = original.url;
const localUrl = computed<string | undefined>(() => originalUrl.value ?? thumbnailUrl.value);
const bgColor = ref<string>("transparent");

const oriUrl = ref<string>(miniImgUrl());
const imgExt = computed<string>(() => getImageExt());
const showOri = ref<boolean>(imgExt.value === "gif" || imageQualityPercent.value === 100);

const imgWidth = computed<string>(() => {
  if (props.data.attributes === undefined) return "auto";
  if (props.data.attributes.width >= 690) return "100%";
  return `${props.data.attributes.width}px`;
});

console.log("tp-image", props.data.insert.image, props.data.attributes);

onMounted(async () => {
  oriUrl.value = miniImgUrl();
  await (showOri.value ? original : thumbnail).load(getLinkUrl());
});

watch([showOverlay, originalUrl], ([open, url]) => {
  if (!open && url) thumbnail.clear();
});

watch(
  () => showOri.value,
  async () => {
    if (!showOri.value) return;
    const showProgress = !showOverlay.value;
    if (showProgress) await showLoading.start("正在加载原图", oriUrl.value);
    try {
      const ext = getImageExt();
      if (!["png", "jpg", "jpeg", "gif", "webp"].includes(ext.toLowerCase())) {
        await original.load(`${oriUrl.value}?format=jpg`);
      } else await original.load(oriUrl.value);
    } finally {
      if (showProgress) await showLoading.end();
    }
  },
);

function miniImgUrl(): string {
  let url: string;
  if (typeof props.data.insert.image === "string") {
    url = props.data.insert.image;
  } else {
    url = props.data.insert.image.url;
  }
  const link = new URL(url);
  return `${link.origin}${link.pathname}`;
}

function getLinkUrl(): string {
  return appStore.getImageUrl(oriUrl.value, imgExt.value);
}

function getImageTitle(): string {
  const res: Array<string> = [];
  if (props.data.attributes) {
    res.push(`宽度：${props.data.attributes.width}px`);
    res.push(`高度：${props.data.attributes.height}px`);
    if (props.data.attributes.size) {
      const size = fmtUtil.size(props.data.attributes.size);
      res.push(`大小：${size}`);
    }
    res.push(`格式：${getImageExt()}`);
    return res.join("\n");
  }
  if (typeof props.data.insert.image !== "string") {
    res.push(`宽度：${props.data.insert.image.width}px`);
    res.push(`高度：${props.data.insert.image.height}px`);
    if (props.data.insert.image.size) {
      const size = fmtUtil.size(Number(props.data.insert.image.size));
      res.push(`大小：${size}`);
    }
    res.push(`格式：${getImageExt()}`);
    return res.join("\n");
  }
  return "";
}

function getImageExt(): string {
  if (props.data.attributes && props.data.attributes.ext) return props.data.attributes.ext;
  if (typeof props.data.insert.image !== "string") {
    return props.data.insert.image.format;
  }
  const arr = oriUrl.value.split(".");
  return arr[arr.length - 1];
}
</script>
<style lang="scss" scoped>
.tp-image-box {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 8px auto;
}

.tp-image-box img {
  width: v-bind(imgWidth); /* stylelint-disable-line value-keyword-case */
  max-width: 100%;
  height: auto;
  border-radius: 4px;
  background: v-bind(bgColor); /* stylelint-disable-line value-keyword-case */
  cursor: pointer;
}

.tp-image-load {
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 8px auto;
  column-gap: 4px;
}

.act {
  position: absolute;
  right: 4px;
  bottom: 4px;
  display: flex;
  width: 25px;
  height: 25px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: var(--tgc-od-white);
  box-shadow: 0 0 4px #00000080;
  cursor: pointer;
}
</style>
