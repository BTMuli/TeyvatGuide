<!-- 胡桃云浏览器授权 -->
<template>
  <v-btn
    v-if="icon && hutao.authorizing"
    aria-label="取消浏览器授权"
    icon="mdi-close"
    title="取消浏览器授权"
    variant="outlined"
    @click="hutao.cancelLogin()"
  />
  <v-btn
    v-else-if="icon"
    :aria-label="loginLabel"
    :disabled="!supported || hutao.busy"
    icon="mdi-login"
    :title="loginLabel"
    variant="outlined"
    @click="hutao.tryLogin()"
  />
  <div v-else class="hutao-login">
    <template v-if="hutao.authorizing">
      <span>等待浏览器授权</span>
      <button class="tg-text-button" type="button" @click="hutao.cancelLogin()">取消</button>
    </template>
    <v-tooltip v-else-if="supported" :text="loginLabel" location="bottom" open-delay="120">
      <template #activator="{ props: tooltipProps }">
        <button
          v-bind="tooltipProps"
          :aria-label="loginLabel"
          class="tg-icon-button hutao-login-trigger"
          type="button"
          :disabled="hutao.busy"
          @click="hutao.tryLogin()"
        >
          <img alt="" class="hutao-login-avatar" src="/platforms/other/hutao.webp" />
          <span aria-hidden="true" class="hutao-login-browser">
            <v-icon icon="mdi-web" size="10" />
          </span>
        </button>
      </template>
    </v-tooltip>
    <span v-else>仅支持 Windows 和 macOS</span>
  </div>
</template>

<script lang="ts" setup>
import useHutaoStore from "@store/hutao.js";
import { platform } from "@tauri-apps/plugin-os";
import { computed } from "vue";

const { icon = false } = defineProps<{ icon?: boolean }>();

const hutao = useHutaoStore();
const supported = ["windows", "macos"].includes(platform());
const loginLabel = computed<string>(() => {
  if (!supported) return "仅支持 Windows 和 macOS";
  return hutao.isLogin || hutao.needsReauth ? "重新授权" : "浏览器授权";
});
</script>

<style lang="scss" scoped>
.hutao-login {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 8px;

  .tg-text-button:hover:not(:disabled) {
    text-decoration: underline;
    text-underline-offset: 2px;
  }
}

.hutao-login-trigger {
  position: relative;
  display: inline-flex;
  width: 32px;
  height: 32px;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
}

.hutao-login-avatar {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: block;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  filter: grayscale(1);
  object-fit: cover;
  opacity: 0.65;
  transition:
    filter var(--motion-duration-fast) var(--motion-ease-standard),
    opacity var(--motion-duration-fast) var(--motion-ease-standard);
}

.hutao-login-trigger:focus-visible .hutao-login-avatar,
.hutao-login-trigger:not(:disabled):hover .hutao-login-avatar {
  filter: grayscale(0);
  opacity: 1;
}

.hutao-login-browser {
  position: absolute;
  right: 2px;
  bottom: 2px;
  display: flex;
  width: 12px;
  height: 12px;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: var(--app-page-bg);
  color: var(--app-page-content);
  pointer-events: none;
}
</style>
