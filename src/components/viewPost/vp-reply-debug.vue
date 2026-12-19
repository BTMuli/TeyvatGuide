<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    blurVal="4px"
    closeAriaLabel="关闭回复调试预览"
    panelWidth="800px"
  >
    <template #header>
      <h2 :id="titleId" class="tpr-debug-heading">回复调试预览</h2>
    </template>
    <div class="tpr-debug-bar">
      <span class="tpr-debug-label">JSON 文件</span>
      <span :title="filePath || '尚未选择文件'" class="tpr-debug-path">
        {{ filePath || "尚未选择文件" }}
      </span>
      <v-btn
        prepend-icon="mdi-folder-open-outline"
        size="small"
        variant="tonal"
        @click="selectFile"
      >
        选择文件
      </v-btn>
    </div>
    <div class="tpr-debug-reply">
      <TprReply v-if="replyData !== null" :modelValue="replyData" mode="main" pinId="0" />
      <div v-else class="tpr-debug-empty">选择回复 JSON 文件后在此预览渲染结果</div>
    </div>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import { open } from "@tauri-apps/plugin-dialog";
import { readTextFile } from "@tauri-apps/plugin-fs";
import TGLogger from "@utils/system/TGLogger.js";
import { ref, shallowRef, useId } from "vue";

import TprReply from "./vp-reply-item.vue";

const visible = defineModel<boolean>();
const titleId = useId();
const filePath = ref<string>("");
const replyData = shallowRef<TGApp.BBS.Reply.ReplyFull | null>(null);

async function selectFile(): Promise<void> {
  const file = await open({
    multiple: false,
    directory: false,
    filter: { name: "JSON", extensions: ["json"] },
  });
  if (file === null) {
    showSnackbar.warn("未选择文件");
    return;
  }
  filePath.value = file;
  try {
    const data = await readTextFile(file);
    replyData.value = JSON.parse(data);
  } catch (error) {
    if (error instanceof Error) {
      showSnackbar.error(`解析失败：${error.message}`);
      await TGLogger.Error(`解析失败：${error.message}`);
      return;
    }
    showSnackbar.error("解析失败");
    await TGLogger.Error(`解析失败: ${error}`);
  }
}
</script>
<style lang="scss" scoped>
.tpr-debug-heading {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.tpr-debug-bar {
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  padding: 8px 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  gap: 8px;
}

.tpr-debug-label {
  flex-shrink: 0;
  color: var(--box-text-4);
  font-size: 13px;
}

.tpr-debug-path {
  overflow: hidden;
  min-width: 0;
  flex: 1;
  color: var(--box-text-1);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tpr-debug-reply {
  display: flex;
  width: 100%;
  flex-direction: column;
}

.tpr-debug-empty {
  display: flex;
  min-height: 120px;
  align-items: center;
  justify-content: center;
  padding: 16px;
  border: 1px dashed var(--common-shadow-1);
  border-radius: 8px;
  color: var(--box-text-4);
  font-size: 13px;
}
</style>
