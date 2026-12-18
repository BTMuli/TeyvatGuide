<template>
  <div class="tc-info-box">
    <div class="tc-info-title">
      <v-icon size="16">mdi-information-outline</v-icon>
      <span>相关信息</span>
    </div>
    <div class="tc-info-grid">
      <TcInfoItem
        :pad="true"
        :title="versionTauri"
        icon="/platforms/tauri.webp"
        subtitle="Tauri 版本"
      >
        <template #subtitleAction>
          <button
            aria-label="打开 Tauri 官网"
            class="tg-icon-button"
            title="打开 Tauri 官网"
            type="button"
            @click="openTauriWebsite"
          >
            <v-icon
              aria-hidden="true"
              color="var(--tgc-od-orange)"
              icon="mdi-open-in-new"
              size="12"
            />
          </button>
        </template>
      </TcInfoItem>
      <TcInfoItem :title="TGBbs.version" icon="/platforms/mhy/mys.webp" subtitle="米游社版本" />
      <TcInfoItem
        :icon="achievementsIcon"
        :pad="true"
        :title="latestAchiVersion"
        subtitle="成就版本"
      />
      <TcInfoItem :title="machineIdDisplay" icon="mdi-chip" subtitle="设备ID">
        <template #subtitleAction>
          <v-btn
            :aria-label="machineIdVisible ? '隐藏设备ID' : '显示设备ID'"
            :aria-pressed="machineIdVisible"
            :icon="machineIdVisible ? 'mdi-eye-off-outline' : 'mdi-eye-outline'"
            :title="machineIdVisible ? '隐藏设备ID' : '显示设备ID'"
            size="20"
            variant="text"
            @click.stop="toggleMachineIdVisibility"
          />
          <button
            aria-label="复制设备ID"
            class="tg-icon-button"
            :disabled="!machineId"
            title="复制设备ID"
            type="button"
            @click="copyMachineId"
          >
            <v-icon
              aria-hidden="true"
              color="var(--tgc-od-orange)"
              icon="mdi-content-copy"
              size="12"
            />
          </button>
        </template>
      </TcInfoItem>
      <TcInfoItem
        :icon="iconPlatform"
        :iconBadge="isMsStore ? '/platforms/other/microsoft-store.webp' : undefined"
        :title="osPlatform"
        iconBadgeAlt="Microsoft Store"
        subtitle="系统平台"
      />
      <TcInfoItem :title="osVersion" icon="mdi-monitor-dashboard" subtitle="系统版本" />
      <TcInfoItem
        :subtitle="`更新于${dbInfo.find((item) => item.key === 'appVersion')?.updated ?? ''}`"
        :title="dbInfo.find((item) => item.key === 'appVersion')?.value ?? ''"
        append="数据库版本"
        icon="mdi-database-search"
      />
      <TcInfoItem
        :subtitle="`更新于${dbInfo.find((item) => item.key === 'dataUpdated')?.updated ?? ''}`"
        :title="dbInfo.find((item) => item.key === 'dataUpdated')?.value ?? ''"
        append="数据库更新"
        icon="mdi-database-sync"
      />
    </div>
  </div>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { commands } from "@skipperndt/plugin-machine-uid";
import TGSqlite from "@Sql/index.js";
import TSUserAchi from "@Sqlm/userAchi.js";
import { app } from "@tauri-apps/api";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { platform, version } from "@tauri-apps/plugin-os";
import TGBbs from "@utils/bbs/TGBbs.js";
import { maskDeviceValue } from "@utils/display/devicePrivacy.js";
import TGLogger from "@utils/system/TGLogger.js";
import { computed, onMounted, ref, shallowRef } from "vue";

import TcInfoItem from "./tc-info-item.vue";

import achievementsIcon from "@/assets/icons/achievements.svg";

const latestAchiVersion = TSUserAchi.getLatestAchiVersion();
const osPlatform = platform();
const osVersion = version();

const isMsStore = ref<boolean>(false);
const machineId = ref<string>("");
const machineIdVisible = ref<boolean>(false);
const machineIdDisplay = computed<string>(() =>
  machineIdVisible.value ? machineId.value : maskDeviceValue(machineId.value),
);
const versionApp = ref<string>("");
const versionTauri = ref<string>("");
const iconPlatform = ref<string>("mdi-microsoft-windows");
const dbInfo = shallowRef<Array<TGApp.Sqlite.AppData.Item>>([]);

async function openTauriWebsite(): Promise<void> {
  try {
    await openUrl("https://v2.tauri.app/");
  } catch (error) {
    if (/\bos error 1223\b/i.test(String(error))) {
      showSnackbar.cancel("已取消打开 Tauri 官网");
      return;
    }
    showSnackbar.error("打开 Tauri 官网失败，请检查默认浏览器设置");
    await TGLogger.Error(`[Config][Info] 打开 Tauri 官网失败：${error}`);
  }
}

async function copyMachineId(): Promise<void> {
  if (!machineId.value) return;
  try {
    await navigator.clipboard.writeText(machineId.value);
    showSnackbar.success("设备ID已复制");
  } catch {
    showSnackbar.error("复制设备ID失败，请重试");
  }
}

function toggleMachineIdVisibility(): void {
  machineIdVisible.value = !machineIdVisible.value;
}

onMounted(async () => {
  if (osPlatform !== "windows") return;
  try {
    isMsStore.value = await invoke<boolean>("is_msix");
  } catch (error) {
    await TGLogger.Warn(`[Config][Info] 检测 MS Store 来源失败: ${String(error)}`);
  }
});

onMounted(async () => {
  versionApp.value = await app.getVersion();
  versionTauri.value = await app.getTauriVersion();
  const deviceRes = await commands.getMachineUid();
  if (deviceRes.status === "ok") {
    machineId.value = deviceRes.data.id ?? "";
  }
  switch (osPlatform) {
    case "linux":
      iconPlatform.value = "mdi-linux";
      break;
    case "macos":
      iconPlatform.value = "mdi-apple";
      break;
    case "ios":
      iconPlatform.value = "mdi-apple-ios";
      break;
    case "windows":
      iconPlatform.value = "mdi-microsoft-windows";
      break;
    default:
      iconPlatform.value = "mdi-desktop-classic";
      break;
  }
  try {
    dbInfo.value = await TGSqlite.getAppData();
  } catch (e) {
    if (e instanceof Error) {
      showSnackbar.warn(`加载数据库错误: ${e.message}`);
      await TGLogger.Error(`加载数据库错误: ${e.message}`);
      return;
    }
    showSnackbar.warn("加载数据库错误，请重置数据库!");
    await TGLogger.Error(`加载数据库错误: ${e}`);
  }
});
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.tc-info-box {
  @include github-styles.github-card;

  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  flex-shrink: 0;
  align-items: flex-start;
  justify-content: center;
  padding: 8px;
  border-radius: 4px;
  font-family: var(--font-text);
  row-gap: 4px;
}

.dark .tc-info-box {
  @include github-styles.github-card("dark");
}

.tc-info-title {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: flex-start;
  color: var(--common-text-title);
  column-gap: 4px;
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
}

.tc-info-grid {
  display: grid;
  width: 100%;
  gap: 8px;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) minmax(0, 1.25fr) minmax(0, 2fr);
}
</style>
