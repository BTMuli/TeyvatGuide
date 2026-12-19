<template>
  <button
    :aria-label="themeTitle"
    :title="themeTitle"
    class="switch-box"
    type="button"
    @click="appStore.changeTheme()"
  >
    <span :class="{ 'is-dark': !isDefault }" class="switch-btn">
      <v-icon aria-hidden="true" size="20">
        {{ isDefault ? "mdi-weather-night" : "mdi-weather-sunny" }}
      </v-icon>
    </span>
  </button>
</template>
<script lang="ts" setup>
import useAppStore from "@store/app.js";
import { computed } from "vue";

const appStore = useAppStore();
const isDefault = computed<boolean>(() => appStore.theme === "default");
const themeTitle = computed<string>(() => (isDefault.value ? "切换到深色模式" : "切换到浅色模式"));
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.switch-box {
  position: fixed;
  z-index: 1;
  top: 16px;
  left: 16px;
  display: flex;
  width: 36px;
  height: 36px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 50%;
  background: var(--tgc-btn-1);
  box-shadow: 1px 3px 6px var(--common-shadow-2);
  color: var(--btn-text);
  cursor: pointer;
  transition:
    transform var(--motion-duration-fast) var(--motion-ease-standard),
    box-shadow var(--motion-duration-fast) var(--motion-ease-standard);

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.switch-box:hover {
  box-shadow: 1px 3px 10px var(--common-shadow-4);
  transform: scale(1.1);
}

.dark .switch-box {
  border: 1px solid var(--common-shadow-1);
  box-shadow: 1px 3px 6px var(--common-shadow-t-2);
}

.switch-btn {
  position: relative;
  z-index: 1;
  display: flex;
  width: 20px;
  height: 20px;
  align-items: center;
  justify-content: center;
  transition: transform var(--motion-duration-slow) var(--motion-ease-decelerate);
}

.switch-btn.is-dark {
  transform: rotate(360deg);
}

@media (prefers-reduced-motion: reduce) {
  .switch-box,
  .switch-btn {
    transition: none;
  }
}
</style>
