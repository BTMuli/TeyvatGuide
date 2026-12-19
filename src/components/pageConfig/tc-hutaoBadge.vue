<!-- 胡桃云账号 -->
<template>
  <v-card class="tch-box" variant="flat">
    <template #prepend>
      <v-avatar image="/platforms/other/hutao.webp" size="36" />
    </template>
    <template #title>胡桃云</template>
    <template #subtitle>{{ hutao.userName ?? "未登录" }}</template>
    <template #text>{{ status }}</template>
    <template #actions>
      <v-spacer />
      <THutaoLogin :icon="true" />
      <v-btn
        :disabled="disabled || !hutao.isLogin"
        aria-label="刷新授权信息"
        icon="mdi-refresh"
        size="small"
        title="刷新授权信息"
        variant="tonal"
        @click="hutao.tryRefreshInfo()"
      />
      <v-btn
        aria-label="祈愿云服务"
        icon="mdi-cart-outline"
        size="small"
        title="祈愿云服务"
        variant="tonal"
        @click="toDonate()"
      />
      <v-btn
        :disabled="disabled || !hutao.isLogin"
        aria-label="退出登录"
        icon="mdi-logout"
        size="small"
        title="退出登录"
        variant="tonal"
        @click="logout"
      />
    </template>
  </v-card>
</template>
<script lang="ts" setup>
import THutaoLogin from "@comp/app/t-hutao-login.vue";
import showDialog from "@comp/func/dialog.js";
import useHutaoStore from "@store/hutao.js";
import { openUrl } from "@tauri-apps/plugin-opener";
import { platform } from "@tauri-apps/plugin-os";
import { computed, onMounted } from "vue";

const hutao = useHutaoStore();
const supported = ["windows", "macos"].includes(platform());
const disabled = computed<boolean>(() => hutao.authorizing || hutao.busy);
const status = computed<string>(() => {
  let text: string;
  if (!supported) text = "仅支持 Windows 和 macOS";
  else if (hutao.authorizing) text = "等待浏览器授权";
  else if (!hutao.isLogin) text = "通过浏览器授权同步祈愿记录";
  else if (hutao.busy) text = "正在检查授权";
  else if (hutao.canUpload === null) text = "上传时检查祈愿云权益";
  else if (hutao.canUpload === undefined) text = "上传资格未知";
  else text = hutao.canUpload ? "可上传和下载祈愿记录" : "仅可下载祈愿记录";
  const github = hutao.profile?.githubAccount?.username;
  return github && hutao.isLogin && !hutao.authorizing ? `${text} · GitHub @${github}` : text;
});

onMounted(async () => await hutao.tryAutoRefresh());

async function toDonate(): Promise<void> {
  await openUrl("https://afdian.com/item/80d3b9decf9011edb5f452540025c377");
}

async function logout(): Promise<void> {
  if (
    await showDialog.check(
      "退出胡桃云账号？",
      hutao.rewardEmail ? "同时清除本机保存的深渊奖励邮箱。" : undefined,
    )
  ) {
    hutao.logout();
  }
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.tch-box {
  @include github-styles.github-card-shadow;

  position: relative;
  width: 100%;
  flex-shrink: 0;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-1);

  :deep(.v-card-title) {
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 16px;
    font-weight: normal;
    line-height: 22px;
  }

  :deep(.v-card-subtitle) {
    color: var(--box-text-4);
    font-size: 12px;
    opacity: 1;
  }

  :deep(.v-card-text) {
    padding-top: 4px;
    padding-bottom: 8px;
    color: var(--box-text-2);
    font-size: 13px;
    line-height: 18px;
  }
}

.dark .tch-box {
  @include github-styles.github-card-shadow("dark");
}
</style>
