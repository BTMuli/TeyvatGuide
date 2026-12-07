<!-- 帖子共用的点赞类型选择与操作 -->
<template>
  <span class="post-like-anchor">
    <v-menu
      v-model="menuOpen"
      :closeDelay="200"
      :closeOnContentClick="false"
      :disabled="unavailable"
      :offset="8"
      :openDelay="150"
      :openOnClick="false"
      :openOnFocus="true"
      :openOnHover="true"
      location="bottom center"
    >
      <template #activator="{ props: menuProps }">
        <button
          v-bind="menuProps"
          :aria-busy="pending"
          :aria-label="actionLabel"
          :aria-pressed="isLiked"
          :class="{ 'post-like--active': isLiked }"
          :disabled="unavailable"
          :title="actionLabel"
          class="post-like tg-icon-button"
          type="button"
          @click.stop="selectType('1')"
        >
          <img
            v-if="selectedIcon"
            :height="iconSize"
            :src="selectedIcon"
            :width="iconSize"
            alt=""
            class="post-like-icon"
            @error="markIconFailed(selectedIcon)"
          />
          <v-icon
            v-else
            :icon="isLiked ? 'mdi-thumb-up' : icon"
            :size="iconSize"
            aria-hidden="true"
          />
          <span>{{ fmtUtil.num(likeCount) }}</span>
        </button>
      </template>
      <div aria-label="选择点赞类型" class="post-like-options" role="group" @click.stop>
        <button
          v-for="item in types"
          :key="item.id"
          :aria-pressed="currentType === String(item.id)"
          :class="{ 'post-like-option--active': currentType === String(item.id) }"
          :disabled="unavailable"
          :title="currentType === String(item.id) ? `取消${item.name}` : item.name"
          class="post-like-option tg-icon-button"
          type="button"
          @click.stop="selectType(item.id)"
        >
          <img
            v-if="iconSource(item)"
            :src="item.tag_url"
            alt=""
            height="32"
            width="32"
            @error="markIconFailed(item.tag_url)"
          />
          <v-icon v-else aria-hidden="true" icon="mdi-thumb-up-outline" size="32" />
          <span>{{ item.name }}</span>
        </button>
      </div>
    </v-menu>
  </span>
</template>

<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import apiHubReq from "@req/apiHubReq.js";
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import useUserStore from "@store/user.js";
import { getLTokenCookie, hasSTokenCredentials } from "@utils/account/accountCookie.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, onScopeDispose, ref, shallowRef, watch } from "vue";

type PostLikeProps = {
  postId: string;
  count: number;
  gameId?: number | string;
  /** 未提供时，仅在普通模式首次点击时查询当前账号的点赞状态。 */
  upvoteType?: TGApp.BBS.Upvote.TypeId;
  disabled?: boolean;
  icon?: string;
  iconSize?: number;
};

const props = withDefaults(defineProps<PostLikeProps>(), {
  disabled: false,
  icon: "mdi-thumb-up-outline",
  iconSize: 14,
});
const emits = defineEmits<{ changed: [state: TGApp.BBS.Upvote.Change] }>();
const { incognito } = storeToRefs(useAppStore());
const { cookie } = storeToRefs(useUserStore());
const { getPostUpvoteTypes, ensurePostUpvoteTypes } = useBBSStore();
const pending = ref<boolean>(false);
const menuOpen = ref<boolean>(false);
const accountChanged = ref<boolean>(false);
const failedIcons = ref<Array<string>>([]);
const confirmed = shallowRef<TGApp.BBS.Upvote.Change>();
const types = computed<Array<TGApp.BBS.Upvote.Item>>(() => getPostUpvoteTypes(props.gameId));
const currentType = computed<string>(() =>
  String(confirmed.value?.upvoteType ?? (accountChanged.value ? 0 : (props.upvoteType ?? 0))),
);
const isLiked = computed<boolean>(() => Number(currentType.value) > 0);
const likeCount = computed<number>(() => confirmed.value?.count ?? props.count);
const unavailable = computed<boolean>(() => incognito.value || props.disabled || pending.value);
const selectedIcon = computed<string>(() => {
  if (!isLiked.value) return "";
  const selected = types.value.find((item) => String(item.id) === currentType.value);
  return selected ? iconSource(selected) : "";
});
const actionLabel = computed<string>(() => {
  if (incognito.value) return "无痕模式下无法点赞";
  if (currentType.value === "1") return "取消点赞";
  return isLiked.value ? "改为普通点赞" : "点赞";
});
let version = 0;

watch(
  [() => props.postId, () => props.gameId, () => props.count, () => props.upvoteType],
  () => {
    version++;
    confirmed.value = undefined;
    menuOpen.value = false;
  },
  { flush: "sync" },
);
watch(
  [cookie, incognito],
  () => {
    version++;
    accountChanged.value = true;
    confirmed.value = undefined;
    menuOpen.value = false;
  },
  { flush: "sync" },
);
watch(menuOpen, (open) => {
  if (open) void ensurePostUpvoteTypes();
});
onMounted(() => void ensurePostUpvoteTypes());
onScopeDispose(() => version++);

function iconSource(item: TGApp.BBS.Upvote.Item): string {
  return failedIcons.value.includes(item.tag_url) ? "" : item.tag_url;
}

function markIconFailed(url: string): void {
  if (!failedIcons.value.includes(url)) failedIcons.value.push(url);
}

async function selectType(upvoteType: TGApp.BBS.Upvote.TypeId): Promise<void> {
  if (unavailable.value) return;
  const accountCookie = cookie.value;
  if (!accountCookie) {
    showSnackbar.error("请先登录");
    return;
  }
  if (!hasSTokenCredentials(accountCookie)) {
    showSnackbar.error("登录凭据不完整，请刷新登录凭据");
    return;
  }
  const currentVersion = version;
  const postId = props.postId;
  const ck = getLTokenCookie(accountCookie);
  const signCookie: TGApp.App.Account.SignCookie = {
    stuid: accountCookie.stuid,
    stoken: accountCookie.stoken,
    mid: accountCookie.mid,
  };
  const isCurrent = (): boolean =>
    version === currentVersion && !incognito.value && !props.disabled;
  pending.value = true;
  menuOpen.value = false;
  try {
    if ((props.upvoteType === undefined || accountChanged.value) && confirmed.value === undefined) {
      const dynamic = await postReq.dynamic([postId], ck);
      if (!isCurrent()) return;
      if (dynamic.retcode !== 0) throw new Error(`[${dynamic.retcode}] ${dynamic.message}`);
      const data = dynamic.data.list.find((item) => item.post_id === postId);
      if (!data) throw new Error("未获取到帖子点赞状态，请重试");
      let currentUpvoteType = data.self_operation?.upvote_type ?? "0";
      let currentCount = data.stat.like_num;
      if (data.is_upvote && data.self_operation?.upvote_type === undefined) {
        const detail = await postReq.post(postId, ck);
        if (!isCurrent()) return;
        if (detail.retcode !== 0) throw new Error(`[${detail.retcode}] ${detail.message}`);
        const detailType = detail.data.post.self_operation?.upvote_type;
        if (detailType === undefined) throw new Error("未获取到帖子点赞类型，请重试");
        currentUpvoteType = detailType;
        currentCount = detail.data.post.stat?.like_num ?? currentCount;
      }
      confirmed.value = { upvoteType: currentUpvoteType, count: currentCount };
    }
    const wasLiked = isLiked.value;
    const cancel = currentType.value === String(upvoteType);
    const count = likeCount.value;
    const resp = await apiHubReq.post.like(postId, signCookie, cancel, upvoteType);
    if (!isCurrent()) return;
    if (resp.retcode !== 0) throw new Error(`[${resp.retcode}] ${resp.message}`);
    const nextType = String(resp.data.current_upvote_type);
    const nowLiked = Number(nextType) > 0;
    confirmed.value = {
      upvoteType: nextType,
      count: Math.max(0, count + Number(nowLiked) - Number(wasLiked)),
    };
    accountChanged.value = false;
    emits("changed", confirmed.value);
    showSnackbar.success(nowLiked ? "点赞成功" : "取消点赞成功");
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
.post-like-anchor {
  display: inline-flex;
  align-items: center;
}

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

.post-like-icon {
  flex-shrink: 0;
  object-fit: contain;
}

.post-like-options {
  display: flex;
  max-width: calc(100vw - 24px);
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 12px;
  background: var(--app-page-bg);
  box-shadow: 0 4px 16px var(--common-shadow-2);
  color: var(--app-page-content);
  gap: 4px;
  overflow-x: auto;
}

.post-like-option {
  min-width: 52px;
  flex-direction: column;
  flex-shrink: 0;
  padding: 8px;
  border-radius: 8px;
  font: inherit;
  font-size: 12px;
  gap: 4px;
  line-height: 16px;
  white-space: nowrap;

  > img {
    object-fit: contain;
  }

  &:hover:not(:disabled),
  &.post-like-option--active {
    background: var(--box-bg-4);
    color: var(--tgc-od-red);
  }
}
</style>
