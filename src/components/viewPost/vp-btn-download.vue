<template>
  <div class="post-download" data-html2canvas-ignore>
    <button
      :aria-busy="busy"
      :aria-label="downloadTitle"
      :disabled="busy || imageUrls.length === 0"
      :title="downloadTitle"
      class="post-download-button"
      type="button"
      @click="downloadImages"
    >
      <Transition name="download-indicator" mode="out-in">
        <span
          v-if="downloading"
          key="progress"
          :class="{ 'is-success': finished && succeeded === total }"
          class="post-download-indicator"
          aria-hidden="true"
        >
          <v-progress-circular
            :modelValue="(completed / total) * 100"
            :size="28"
            :width="4"
            tag="span"
          />
          <span class="post-download-count">{{ succeeded }}</span>
        </span>
        <v-icon v-else key="download" aria-hidden="true" size="20">mdi-download</v-icon>
      </Transition>
    </button>
  </div>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import { downloadDir } from "@tauri-apps/api/path";
import { open } from "@tauri-apps/plugin-dialog";
import { remove } from "@tauri-apps/plugin-fs";
import { openPath } from "@tauri-apps/plugin-opener";
import { getPostImageDownloadUrls } from "@utils/bbs/postImage.js";
import {
  createPostImageDownloadDirectory,
  downloadPostImages,
} from "@utils/bbs/postImageDownload.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { computed, ref } from "vue";

type PostDownloadProps = {
  source: TGApp.BBS.Post.FullData;
  nodes: Array<TGApp.BBS.SctPost.Base>;
};

const props = defineProps<PostDownloadProps>();
const busy = ref<boolean>(false);
const downloading = ref<boolean>(false);
const finished = ref<boolean>(false);
const completed = ref<number>(0);
const succeeded = ref<number>(0);
const total = ref<number>(0);
const imageUrls = computed<Array<string>>(() =>
  getPostImageDownloadUrls(props.nodes, props.source.image_list),
);
const downloadTitle = computed<string>(() => {
  if (finished.value) {
    return `图片下载完成：成功 ${succeeded.value} 张，失败 ${total.value - succeeded.value} 张`;
  }
  if (downloading.value) {
    return `正在下载图片 ${completed.value}/${total.value}，已保存 ${succeeded.value} 张`;
  }
  if (busy.value) return "正在选择下载目录";
  if (imageUrls.value.length === 0) return "帖子中没有可下载的图片";
  return `下载帖子图片（${imageUrls.value.length} 张）`;
});

async function downloadImages(): Promise<void> {
  if (busy.value || imageUrls.value.length === 0) return;
  const urls = [...imageUrls.value];
  const postId = props.source.post.post_id;
  busy.value = true;
  finished.value = false;
  completed.value = 0;
  succeeded.value = 0;
  total.value = urls.length;
  let suggestedDirectory: string | undefined;
  let selectedDirectory: string | undefined;
  let completedDirectory: string | undefined;
  try {
    suggestedDirectory = await createPostImageDownloadDirectory(await downloadDir(), postId);
    const directory = await open({
      title: "选择图片保存目录",
      directory: true,
      multiple: false,
      defaultPath: suggestedDirectory,
    });
    if (directory === null) return;
    selectedDirectory = directory;
    downloading.value = true;
    const result = await downloadPostImages(urls, directory, (current, _total, saved) => {
      completed.value = current;
      succeeded.value = saved;
    });
    succeeded.value = result.succeeded;
    completed.value = urls.length;
    finished.value = true;
    if (result.succeeded > 0) completedDirectory = result.directory;
    if (result.failed === 0) {
      showSnackbar.success(`已下载 ${result.succeeded} 张图片`);
    } else if (result.succeeded > 0) {
      showSnackbar.warn(`已下载 ${result.succeeded} 张图片，失败 ${result.failed} 张`, 3000);
    } else {
      showSnackbar.error("图片全部下载失败，请检查网络或目录权限后重试", 3000);
    }
  } catch (error) {
    const message = TGHttps.getErrMsg(error);
    showSnackbar.error(`下载帖子图片失败：${message}`, 3000);
    await TGLogger.Error(`[PostDownload][${postId}] ${message}`);
  } finally {
    if (suggestedDirectory && selectedDirectory !== suggestedDirectory) {
      try {
        await remove(suggestedDirectory);
      } catch (error) {
        await TGLogger.Warn(`[PostDownload] 未移除预建目录：${TGHttps.getErrMsg(error)}`).catch(
          () => undefined,
        );
      }
    }
    if (finished.value) {
      await new Promise<void>((resolve) => setTimeout(resolve, 1200));
    }
    if (completedDirectory) {
      try {
        await openPath(completedDirectory);
      } catch (error) {
        showSnackbar.warn("图片已下载，但无法打开保存目录", 3000);
        await TGLogger.Warn(`[PostDownload] 打开目录失败：${TGHttps.getErrMsg(error)}`).catch(
          () => undefined,
        );
      }
    }
    downloading.value = false;
    if (finished.value) {
      await new Promise<void>((resolve) => setTimeout(resolve, 320));
    }
    finished.value = false;
    busy.value = false;
  }
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.post-download {
  position: fixed;
  z-index: 1;
  top: 112px;
  right: 16px;
}

.post-download-button {
  @include github-styles.github-card;

  display: flex;
  width: 36px;
  height: 36px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 0;
  border-radius: 50%;
  color: var(--app-page-content);
  cursor: pointer;
  transition: transform 0.3s cubic-bezier(0.4, 0, 0.2, 1);

  &:disabled {
    cursor: default;
    opacity: 0.5;
  }

  &[aria-busy="true"] {
    opacity: 1;
  }

  &:focus-visible {
    outline: 2px solid var(--common-text-title);
    outline-offset: 2px;
  }

  &:hover:not(:disabled) {
    transform: scale(1.15);
  }

  &:active:not(:disabled) {
    transform: scale(0.95);
  }
}

.dark .post-download-button {
  @include github-styles.github-card("dark");
}

.post-download-indicator {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;

  &.is-success :deep(.v-progress-circular) {
    color: var(--tgc-od-green);
  }
}

.post-download-count {
  position: absolute;
  font-size: 10px;
  line-height: 16px;
}

.download-indicator-enter-active,
.download-indicator-leave-active {
  transition:
    opacity 160ms ease,
    transform 160ms ease;
}

.download-indicator-enter-from,
.download-indicator-leave-to {
  opacity: 0;
  transform: scale(0.8);
}

@media (prefers-reduced-motion: reduce) {
  .download-indicator-enter-active,
  .download-indicator-leave-active {
    transition: none;
  }

  .post-download-button {
    transition: none;

    &:hover:not(:disabled),
    &:active:not(:disabled) {
      transform: none;
    }
  }
}
</style>
