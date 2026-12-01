<template>
  <span @click="showOverlay()" v-html="parseHtmlText(decodeURIComponent(props.content))" />
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { parseHtmlText } from "@utils/common/toolFunc.js";

type TLinkProps = { link: string; content: string };
const props = defineProps<TLinkProps>();

async function showOverlay() {
  const { WikiHyperLinkData } = await import("@/data/modules/app/hyperlink.js");
  const find = WikiHyperLinkData.find((i) => i.id.toString() === props.link.slice(1));
  if (!find) {
    showSnackbar.warn("未获取到对应HyperLink数据");
    return;
  }
  const { default: showHyperLink } = await import("@comp/func/hyperlink.js");
  await showHyperLink({ ...find, id: props.link });
}
</script>
<style lang="scss">
t-link {
  cursor: pointer;
  filter: var(--gs-filter);
}
</style>
