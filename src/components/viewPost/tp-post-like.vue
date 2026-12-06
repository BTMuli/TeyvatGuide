<!-- 帖子卡片共用的点赞操作 -->
<template>
  <button
    :aria-busy="pending"
    :aria-label="actionLabel"
    :aria-pressed="isLiked"
    :class="{ 'post-like--active': isLiked }"
    :disabled="incognito || disabled || pending"
    :title="actionLabel"
    class="post-like tg-icon-button"
    type="button"
    @click.stop="toggleLike"
  >
    <v-icon :icon="isLiked ? 'mdi-thumb-up' : icon" :size="iconSize" aria-hidden="true" />
    <span>{{ fmtUtil.num(likeCount) }}</span>
  </button>
</template>

<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import apiHubReq from "@req/apiHubReq.js";
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useUserStore from "@store/user.js";
import { getLTokenCookie } from "@utils/account/accountCookie.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onScopeDispose, ref, shallowRef, watch } from "vue";

type PostLikeProps = {
  postId: string;
  count: number;
  /** 未提供时，仅在普通模式首次点击时查询当前账号的点赞状态。 */
  liked?: boolean;
  disabled?: boolean;
  icon?: string;
  iconSize?: number;
};

const props = withDefaults(defineProps<PostLikeProps>(), {
  liked: undefined,
  disabled: false,
  icon: "mdi-thumb-up-outline",
  iconSize: 14,
});
const { incognito } = storeToRefs(useAppStore());
const { cookie } = storeToRefs(useUserStore());
const pending = ref<boolean>(false);
const confirmed = shallowRef<{ liked: boolean; count: number }>();
const isLiked = computed<boolean>(() => confirmed.value?.liked ?? props.liked ?? false);
const likeCount = computed<number>(() => confirmed.value?.count ?? props.count);
const actionLabel = computed<string>(() => {
  if (incognito.value) return "无痕模式下无法点赞";
  return isLiked.value ? "取消点赞" : "点赞";
});
let version = 0;

watch(
  [() => props.postId, () => props.count, () => props.liked, cookie, incognito],
  () => {
    version++;
    confirmed.value = undefined;
  },
  { flush: "sync" },
);
onScopeDispose(() => version++);

async function toggleLike(): Promise<void> {
  if (incognito.value || props.disabled || pending.value) return;
  const accountCookie = cookie.value;
  if (!accountCookie || !accountCookie.ltoken_v2.trim()) {
    showSnackbar.error("请先登录");
    return;
  }
  const currentVersion = version;
  const postId = props.postId;
  const ck = getLTokenCookie(accountCookie);
  const isCurrent = (): boolean =>
    version === currentVersion && !incognito.value && !props.disabled;
  pending.value = true;
  try {
    if (props.liked === undefined && confirmed.value === undefined) {
      const dynamic = await postReq.dynamic([postId], ck);
      if (!isCurrent()) return;
      if (dynamic.retcode !== 0) throw new Error(`[${dynamic.retcode}] ${dynamic.message}`);
      const data = dynamic.data.list.find((item) => item.post_id === postId);
      if (!data) throw new Error("未获取到帖子点赞状态，请重试");
      confirmed.value = { liked: data.is_upvote, count: data.stat.like_num };
    }
    const cancel = isLiked.value;
    const count = likeCount.value;
    const resp = await apiHubReq.post.like(postId, ck, cancel);
    if (!isCurrent()) return;
    if (resp.retcode !== 0) throw new Error(`[${resp.retcode}] ${resp.message}`);
    confirmed.value = { liked: !cancel, count: Math.max(0, count + (cancel ? -1 : 1)) };
    showSnackbar.success(cancel ? "取消点赞成功" : "点赞成功");
  } catch (error) {
    if (!isCurrent()) return;
    const message = TGHttps.getErrMsg(error);
    showSnackbar.error(`点赞操作失败：${message}`);
    await TGLogger.Warn(`[PostLike][${postId}] 点赞操作失败：${message}`);
  } finally {
    pending.value = false;
  }
}
</script>

<style lang="scss" scoped>
.post-like {
  display: inline-flex;
  align-items: center;
  padding: 0;
  color: inherit;
  font: inherit;
  gap: 2px;
  line-height: inherit;
  white-space: nowrap;

  > .v-icon {
    flex-shrink: 0;
  }

  &:hover:not(:disabled) > .v-icon {
    color: var(--tgc-od-red);
  }

  &.post-like--active {
    color: var(--tgc-od-red);
  }
}
</style>
