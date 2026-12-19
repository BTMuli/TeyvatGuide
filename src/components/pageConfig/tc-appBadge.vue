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
        <v-icon color="var(--tgc-white-1)" size="22">mdi-update</v-icon>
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
.tab-box {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 12px;
  border-radius: 8px;
  background-image: linear-gradient(
    to right,
    #f78ca0ff 0%,
    #f9748fff 19%,
    #fd868cff 60%,
    #fe9a8bff 100%
  );
  box-shadow: 0 4px 12px var(--common-shadow-2);
  gap: 4px;
}

.tab-icon {
  width: 180px;
  height: 180px;
  aspect-ratio: 1 / 1;
  filter: drop-shadow(0 4px 8px #00000026);
}

.tab-title {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  padding: 2px 8px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tgc-yellow-1);
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  line-height: 22px;
  text-align: center;
  text-shadow: 0 0 2px #13547acc;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    transform var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    background: #ffffff24;
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-white-1);
    outline-offset: 2px;
  }
}

.tab-version {
  color: var(--tgc-white-1);
  font-family: var(--font-title);
  font-size: 13px;
  font-weight: normal;
  line-height: 18px;
  text-align: center;
  text-shadow: 0 0 2px #13547acc;
  word-break: break-all;
}

.tab-links {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-top: 4px;
  column-gap: 10px;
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
  padding: 2px;
  border: 1px solid #ffffff40;
  border-radius: 8px;
  backdrop-filter: blur(12px);
  background: #ffffff1f;
  cursor: pointer;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard),
    transform var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    border-color: #ffffff80;
    background: #ffffff38;
    transform: translateY(-1px);
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-white-1);
    outline-offset: 2px;
  }

  img {
    width: 26px;
    height: 26px;
    object-fit: contain;
  }
}
</style>
