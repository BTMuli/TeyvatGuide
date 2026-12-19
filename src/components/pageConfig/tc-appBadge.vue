<template>
  <div class="tab-box">
    <img alt="App" class="tab-icon" src="/icon.webp" />
    <button
      aria-label="前往 GitHub Release"
      class="tab-title"
      title="前往 GitHub Release"
      type="button"
      @click="toRelease()"
    >
      TeyvatGuide Beta
    </button>
    <div class="tab-version">{{ versionApp }}_{{ buildTime }}</div>
    <div class="tab-links">
      <button
        aria-label="加入反馈群"
        class="tab-link"
        title="加入反馈群"
        type="button"
        @click="toGroup()"
      >
        <img alt="qq" src="/platforms/other/qq.webp" />
      </button>
      <button
        :aria-label="`查看当前提交 ${buildHash}`"
        :title="`当前提交：${buildHash}`"
        class="tab-link"
        type="button"
        @click="toGithub()"
      >
        <img alt="github" src="/platforms/other/github.webp" />
      </button>
      <button
        aria-label="查看商店页面"
        class="tab-link"
        title="查看商店页面"
        type="button"
        @click="toStore()"
      >
        <img alt="store" src="/platforms/other/microsoft-store.webp" />
      </button>
      <button
        aria-label="查看更新说明"
        class="tab-link"
        title="查看更新说明"
        type="button"
        @click="toSite()"
      >
        <v-icon color="var(--app-page-content)" size="20">mdi-update</v-icon>
      </button>
    </div>
  </div>
  <TAppChangelog v-model="showChangelog" />
</template>
<script lang="ts" setup>
import TAppChangelog from "@comp/app/t-app-changelog.vue";
import { app } from "@tauri-apps/api";
import { openUrl } from "@tauri-apps/plugin-opener";
import { onMounted, ref } from "vue";

// @ts-expect-error import.meta
const buildTime = import.meta.env.VITE_BUILD_TIME;
// @ts-expect-error import.meta
const buildHash = import.meta.env.VITE_COMMIT_HASH;
const versionApp = ref<string>();
const showChangelog = ref<boolean>(false);

onMounted(async () => (versionApp.value = await app.getVersion()));

async function toRelease(): Promise<void> {
  await openUrl("https://github.com/BTMuli/TeyvatGuide/releases/latest");
}

async function toGroup(): Promise<void> {
  await openUrl("https://qm.qq.com/q/hUxIfSWluo");
}

async function toGithub(): Promise<void> {
  await openUrl(`https://github.com/BTMuli/TeyvatGuide/commit/${buildHash}`);
}

async function toStore(): Promise<void> {
  await openUrl("https://apps.microsoft.com/detail/9NLBNNNBNSJN");
}

function toSite(): void {
  showChangelog.value = true;
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.tab-box {
  @include github-styles.github-card-shadow;

  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 16px 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  gap: 6px;
}

.dark .tab-box {
  @include github-styles.github-card-shadow("dark");
}

.tab-icon {
  width: 112px;
  height: 112px;
  border-radius: 12px;
  aspect-ratio: 1 / 1;
}

.tab-title {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  padding: 2px 8px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--common-text-title);
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  line-height: 22px;
  text-align: center;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    background: var(--box-bg-2);
    color: var(--tgc-od-orange);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.tab-version {
  color: var(--box-text-4);
  font-family: var(--font-text);
  font-size: 12px;
  line-height: 16px;
  text-align: center;
  word-break: break-all;
}

.tab-links {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-top: 4px;
  column-gap: 8px;
}

.tab-link {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: flex;
  width: 36px;
  height: 36px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 4px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-2);
  cursor: pointer;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-3);
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  img {
    width: 22px;
    height: 22px;
    object-fit: contain;
  }
}
</style>
