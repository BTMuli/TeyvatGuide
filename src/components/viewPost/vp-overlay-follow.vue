<template>
  <TOverlay v-model="visible" motion="fluent">
    <div class="vp-of-box">
      <div class="vo-of-top">
        <div class="vo-oft-left">
          <img alt="icon" src="/platforms/mhy/mys.webp" />
          <div class="vo-oft-info">
            <span class="vo-oft-title">关注动态</span>
            <span class="vo-oft-sub">
              <span>已加载</span>
              <span class="vo-oft-hint">{{ posts.length }}</span>
              <span>条</span>
            </span>
          </div>
        </div>
        <div class="vo-oft-right">
          <span class="vp-of-sub">{{ fmtUtil.dateTime(Date.now()) }}</span>
          <v-btn :icon="true" :loading class="vo-of-btn" size="24" @click="loadMore(true)">
            <v-icon size="16">mdi-refresh</v-icon>
          </v-btn>
        </div>
      </div>
      <div ref="listRef" class="vp-of-list">
        <div v-if="loading && posts.length === 0" class="vp-of-state">
          <v-progress-circular color="var(--tgc-od-blue)" indeterminate size="24" />
          <span>正在加载关注动态…</span>
        </div>
        <div v-else-if="posts.length === 0" class="vp-of-state">暂无关注动态</div>
        <TPostcard
          v-for="post in posts"
          :key="post.post.post_id"
          :post
          class="vp-of-list-item"
          @user-click="toUserProfile"
        />
      </div>
    </div>
  </TOverlay>
</template>
<script lang="ts" setup>
import TOverlay from "@comp/app/t-overlay.vue";
import TPostcard from "@comp/app/t-postcard.vue";
import showSnackbar from "@comp/func/snackbar.js";
import { useBoxReachBottom } from "@hooks/reachBottom.js";
import painterReq from "@req/painterReq.js";
import useUserStore from "@store/user.js";
import { openCommunityProfile } from "@utils/community/profile.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { ref, shallowRef, useTemplateRef, watch } from "vue";

const { cookie } = storeToRefs(useUserStore());

const listEl = useTemplateRef<HTMLElement>("listRef");
const { isReachBottom } = useBoxReachBottom(listEl);

const visible = defineModel<boolean>();

const offset = ref<number>();
const isLast = ref<boolean>(false);
const loading = ref<boolean>(false);
const posts = shallowRef<Array<TGApp.BBS.Post.FullData>>([]);

watch(
  () => isReachBottom.value,
  async () => {
    if (!isReachBottom.value) return;
    await loadMore();
  },
);
watch(
  () => visible.value,
  async () => {
    if (visible.value) await loadMore(true);
  },
);

async function loadMore(refresh: boolean = false): Promise<void> {
  if (loading.value) return;
  if (refresh) {
    offset.value = undefined;
    isLast.value = false;
  }
  if (!cookie.value) {
    showSnackbar.warn("请登录后再试");
    visible.value = false;
    return;
  }
  if (isLast.value) {
    showSnackbar.warn("没有更多了");
    return;
  }
  loading.value = true;
  let resp: TGApp.BBS.Post.FollowPostResp | undefined;
  try {
    resp = await painterReq.follow(cookie.value, offset.value);
    if (resp.retcode !== 0) {
      showSnackbar.warn(`[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[VpOverlayFollow][loadMore] [${resp.retcode}] ${resp.message}`);
      loading.value = false;
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取关注帖子失败：${errMsg}`);
    await TGLogger.Error(`[VpOverlayFollow][loadMore] 获取关注帖子失败`);
    await TGLogger.Error(`[VpOverlayFollow][loadMore] ${e}`);
    loading.value = false;
    return;
  }
  if (!resp) {
    loading.value = false;
    return;
  }
  offset.value = resp.data.next_offset;
  isLast.value = resp.data.is_last;
  if (refresh) posts.value = resp.data.list;
  else posts.value = posts.value.concat(resp.data.list);
  loading.value = false;
  showSnackbar.success(`成功加载 ${resp.data.list.length} 条数据`);
  if (refresh && listEl.value) {
    listEl.value.scrollTo({
      top: 0,
      behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches
        ? "instant"
        : "smooth",
    });
  }
}

async function toUserProfile(user: TGApp.BBS.Post.User, gid: number): Promise<void> {
  visible.value = false;
  await openCommunityProfile(user.uid, gid);
}
</script>
<style lang="scss" scoped>
.vp-of-box {
  position: relative;
  display: flex;
  width: 400px;
  height: 500px;
  box-sizing: border-box;
  flex-direction: column;
  align-items: flex-start;
  justify-content: flex-start;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 12px;
  background-color: var(--box-bg-1);
  box-shadow: 0 8px 24px var(--common-shadow-t-4);
  row-gap: 8px;
}

.vo-of-top {
  position: relative;
  display: flex;
  width: 100%;
  flex-shrink: 0;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.vo-oft-left {
  position: relative;
  display: flex;
  align-items: center;
  font-weight: normal;
  gap: 4px;

  img {
    width: 32px;
    height: 32px;
    border-radius: 4px;
    object-fit: cover;
  }
}

.vo-oft-info {
  position: relative;
  display: flex;
  flex-direction: column;
  place-content: flex-start center;
}

.vo-oft-title {
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  line-height: 20px;
}

.vo-oft-sub {
  position: relative;
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: flex-start;
  column-gap: 4px;
  font-size: 12px;
  line-height: 12px;

  .vo-oft-hint {
    color: var(--tgc-od-blue);
  }
}

.vo-oft-right {
  display: flex;
  align-items: center;
  gap: 8px;
}

.vp-of-sub {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.vo-of-btn {
  border-radius: 4px;
  background: var(--tgc-btn-1);
  color: var(--btn-text);
  font-family: var(--font-title);
  font-weight: normal;

  /* 处理 loading circle size */

  :deep(.v-progress-circular) {
    margin: 4px;
  }
}

.dark .vo-of-btn {
  border: 1px solid var(--common-shadow-2);
}

.vp-of-list {
  position: relative;
  display: flex;
  width: 100%;
  min-height: 0;
  box-sizing: border-box;
  flex: 1;
  flex-direction: column;
  padding-right: 2px;
  overflow-y: auto;
  row-gap: 8px;
}

.vp-of-state {
  display: flex;
  min-height: 140px;
  align-items: center;
  justify-content: center;
  color: var(--box-text-4);
  font-size: 13px;
  gap: 8px;
}

.vp-of-list-item {
  height: fit-content;
  flex-shrink: 0;
}
</style>
