<template>
  <button v-if="content" part="link" type="button" @click="openLink">
    <span v-html="parseHtmlText(decodeURIComponent(content))" />
    <svg
      aria-hidden="true"
      data-html2canvas-ignore
      fill="none"
      part="icon"
      stroke="currentColor"
      stroke-linecap="round"
      stroke-width="2"
      viewBox="0 0 24 24"
    >
      <template v-if="isTerm">
        <circle cx="12" cy="12" r="10" />
        <path d="M12 11v5m0-9v.2" stroke-width="2.6" />
      </template>
      <template v-else>
        <circle cx="12" cy="12" r="7.5" />
        <path d="M12 1v5m0 12v5M1 12h5m12 0h5" />
        <circle cx="12" cy="12" fill="currentColor" r="2" stroke="none" />
      </template>
    </svg>
  </button>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { parseHtmlText } from "@utils/common/toolFunc.js";
import { computed, useHost } from "vue";

type TLinkProps = { link: string; content: string };
const { link, content } = defineProps<TLinkProps>();
const host = useHost();
const isTerm = computed<boolean>(() => link.startsWith("N"));

async function openLink(): Promise<void> {
  // 角色引用交给所在的图鉴处理，避免同编号的普通词条被误打开。
  if (!isTerm.value) {
    const request = new CustomEvent("character-link", {
      bubbles: true,
      cancelable: true,
      detail: link,
    });
    host?.dispatchEvent(request);
    if (!request.defaultPrevented) showSnackbar.warn("未找到对应的角色资料");
    return;
  }
  const { WikiHyperLinkData } = await import("@/data/modules/app/hyperlink.js");
  const find = WikiHyperLinkData.find((i) => `N${i.id}` === link);
  if (!find) {
    showSnackbar.warn("未找到对应的词条");
    return;
  }
  const { default: showHyperLink } = await import("@comp/func/hyperlink.js");
  await showHyperLink({ ...find, id: link });
}
</script>
<style lang="scss">
t-link {
  filter: var(--gs-filter);

  &::part(link) {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    cursor: pointer;
    font: inherit;
    text-align: inherit;
    white-space: nowrap;
  }

  &::part(icon) {
    width: 0.65em;
    height: 0.65em;
    margin: 0 4px 0 1px;
    vertical-align: 0.35em;
  }
}
</style>
