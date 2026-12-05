<!-- 设置自动清理缓存阈值浮窗 -->
<template>
  <TopOverlay
    v-model="model"
    :closeDisabled="saving"
    :outerClose="!saving"
    blurVal="10px"
    closeAriaLabel="关闭缓存设置"
    contentMaxHeight="none"
    panelWidth="400px"
    :showShare="false"
    :titleId
    @close="handleCancel"
  >
    <template #icon>
      <v-icon icon="mdi-broom" size="28" />
    </template>
    <template #header>
      <div class="tcs-heading-text">
        <h2 :id="titleId" class="tcs-title">自动清理缓存</h2>
        <p>启动或保存阈值时检查，超限后清理</p>
      </div>
    </template>

    <form class="tcs-form" @submit.prevent="handleSave">
      <v-number-input
        v-model="draft"
        :disabled="saving"
        :error-messages="validationMessage"
        :max="CACHE_THRESHOLD_MAX"
        :min="CACHE_THRESHOLD_MIN"
        :step="1"
        class="tcs-input"
        control-variant="split"
        density="compact"
        hint="0–4096，0关闭"
        hide-details="auto"
        label="缓存阈值"
        persistent-hint
        suffix="MiB"
        type="number"
        variant="outlined"
      />
    </form>

    <template #footer>
      <v-btn :disabled="saving" variant="text" @click="handleCancel">取消</v-btn>
      <v-btn
        :disabled="saving || validationMessage !== '' || draft === cacheCleanupThresholdMib"
        :loading="saving"
        prepend-icon="mdi-check"
        variant="flat"
        @click="handleSave"
      >
        保存
      </v-btn>
    </template>
  </TopOverlay>
</template>

<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import useAppStore from "@store/app.js";
import { core } from "@tauri-apps/api";
import { getCacheDir } from "@utils/common/toolFunc.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, ref, useId, watch } from "vue";

const CACHE_THRESHOLD_MIN = 0;
const CACHE_THRESHOLD_MAX = 4096;

const emits = defineEmits<{ cacheSizeChanged: [size: number] }>();
const model = defineModel<boolean>({ required: true });
const { cacheCleanupThresholdMib } = storeToRefs(useAppStore());
const draft = ref<number | null>(cacheCleanupThresholdMib.value);
const saving = ref<boolean>(false);
const titleId = useId();

const validationMessage = computed<string>(() => {
  const value = draft.value;
  if (value === null || !Number.isFinite(value)) return "请输入缓存阈值";
  if (!Number.isInteger(value) || value < CACHE_THRESHOLD_MIN || value > CACHE_THRESHOLD_MAX) {
    return `请输入 ${CACHE_THRESHOLD_MIN} 到 ${CACHE_THRESHOLD_MAX} 之间的整数`;
  }
  return "";
});

watch(
  model,
  (visible) => {
    if (visible) draft.value = cacheCleanupThresholdMib.value;
  },
  { immediate: true },
);

function getErrorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

async function readCacheSize(): Promise<number> {
  const cacheDir = await getCacheDir();
  if (cacheDir === false) throw new Error("获取缓存目录失败");
  let total = 0;
  for (const dir of cacheDir) {
    total += await core.invoke<number>("get_dir_size", { path: dir, ignoreMissing: true });
  }
  return total;
}

function handleCancel(): void {
  if (saving.value) return;
  draft.value = cacheCleanupThresholdMib.value;
  model.value = false;
}

async function handleSave(): Promise<void> {
  if (saving.value || validationMessage.value !== "") return;
  const value = draft.value;
  if (value === null || value === cacheCleanupThresholdMib.value) {
    model.value = false;
    return;
  }
  saving.value = true;
  cacheCleanupThresholdMib.value = value;
  if (value === 0) {
    model.value = false;
    saving.value = false;
    showSnackbar.success("已保存，已关闭自动清理");
    return;
  }

  let cacheChecked = false;
  try {
    await core.invoke("trim_app_cache", { thresholdMib: value });
    cacheChecked = true;
    emits("cacheSizeChanged", await readCacheSize());
  } catch (error) {
    await TGLogger.Error(
      `[TcoCacheSetting][handleSave] ${
        cacheChecked ? "读取缓存大小失败" : "缓存检查失败"
      } ${getErrorMessage(error)}`,
    );
    model.value = false;
    if (cacheChecked) showSnackbar.warn("已保存，缓存检查完成但读取缓存大小失败");
    else showSnackbar.error("阈值已保存，缓存检查失败");
    return;
  } finally {
    saving.value = false;
  }
  model.value = false;
  showSnackbar.success("已保存，缓存检查完成");
}
</script>

<style lang="scss" scoped>
.tcs-heading-text {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: 4px;

  p {
    margin: 0;
    color: var(--box-text-2);
    font-size: 12px;
    line-height: 16px;
    white-space: nowrap;
  }
}

.tcs-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  line-height: 26px;
}

.tcs-form {
  width: 100%;
  padding: 16px 0 4px;
}

.tcs-input {
  width: 100%;
}
</style>
