<template>
  <img v-if="localUrl" :alt :class="props.class" :src="localUrl" :title @click="emits('click')" />
  <span v-else :data-tg-share-image-pending="src ? '' : undefined" class="progress">
    <v-progress-circular :size color="blue" data-html2canvas-ignore indeterminate tag="span" />
  </span>
</template>
<script lang="ts" setup>
import useAppStore from "@store/app.js";
import { watch } from "vue";

import useImageObjectUrl from "@/hooks/useImageObjectUrl.js";

type TMiImgProps = {
  src: string;
  alt: string;
  title?: string;
  class?: string;
  ori?: boolean;
  size?: number;
};
type TMiImgEmits = { click: [] };
const props = withDefaults(defineProps<TMiImgProps>(), { size: 25 });
const emits = defineEmits<TMiImgEmits>();

const appStore = useAppStore();
const imageUrl = useImageObjectUrl();
const localUrl = imageUrl.url;

watch(() => props.src, loadSource, { immediate: true });

function getRemoteLink(): string {
  return props.ori ? props.src : appStore.getImageUrl(props.src);
}

async function loadSource(): Promise<void> {
  if (!props.src) {
    imageUrl.clear();
    return;
  }
  if (!props.src.startsWith("http")) {
    imageUrl.set(props.src);
    return;
  }
  await imageUrl.load(getRemoteLink());
}
</script>
<style lang="scss" scoped>
.progress {
  position: relative;
  display: flex;
  width: v-bind("`${props.size}px`");
  height: v-bind("`${props.size}px`");
  align-items: center;
  justify-content: center;
}
</style>
