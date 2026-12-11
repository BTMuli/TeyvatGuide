<!-- 帖子卡片数据行的分享入口，@since Beta v0.14.2 -->
<template>
  <button
    :aria-busy="loading"
    :aria-label="label"
    :disabled="disabled || loading"
    :title="label"
    class="post-share tg-text-button"
    type="button"
    @click.stop="emits('share')"
  >
    <span aria-hidden="true" class="post-share-mark">
      <v-icon
        :class="{ 'post-share-icon--active': reported }"
        :icon
        :size="iconSize"
        :style="{ opacity: loading ? 0 : undefined }"
        class="post-share-icon"
      />
      <v-progress-circular
        v-if="loading"
        :size="iconSize"
        :width="2"
        data-html2canvas-ignore
        indeterminate
        tag="span"
      />
    </span>
    <span v-if="count !== undefined">{{ fmtUtil.num(count) }}</span>
  </button>
</template>

<script lang="ts" setup>
import fmtUtil from "@utils/display/fmtUtil.js";
import { hasReportedPostShare } from "@utils/share/reportPostShare.js";
import { computed } from "vue";

type PostShareProps = {
  postId: string;
  count?: number;
  disabled?: boolean;
  icon: string;
  iconSize: number;
  loading?: boolean;
};

const { count, disabled, icon, iconSize, loading, postId } = defineProps<PostShareProps>();
const reported = computed(() => hasReportedPostShare(postId));
const emits = defineEmits<{ share: [] }>();
const label = computed<string>(() => {
  if (loading) return "正在生成分享图";
  const action = reported.value ? "生成分享图（已上报转发）" : "生成分享图";
  return count === undefined ? action : `${action} · 转发数：${fmtUtil.num(count)}`;
});
</script>

<style lang="scss" scoped>
.post-share-mark {
  display: inline-grid;
  flex-shrink: 0;
  place-items: center;

  > * {
    grid-area: 1 / 1;
  }
}

.post-share {
  &:hover:not(:disabled) .post-share-icon:not(.post-share-icon--active) {
    color: var(--tgc-od-blue);
  }

  .post-share-icon--active {
    color: var(--btn-text);
  }

  &:disabled {
    opacity: 1;
  }
}
</style>
