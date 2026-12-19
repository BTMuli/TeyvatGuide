<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    class="vp-of-overlay"
    closeAriaLabel="关闭关注动态"
    contentMaxHeight="none"
    panelWidth="480px"
  >
    <template #icon>
      <img alt="" class="vp-of-icon" src="/platforms/mhy/mys.webp" />
    </template>
    <template #header>
      <div class="vp-of-heading">
        <h2 :id="titleId" class="vp-of-title">关注动态</h2>
        <span class="vp-of-sub">已加载 {{ posts.length }} 条</span>
      </div>
    </template>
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
    <template #footerStart>
      <span>{{ isLast ? "已加载全部动态" : "下滑列表可加载更多" }}</span>
    </template>
    <template #footer>
      <v-btn :loading prepend-icon="mdi-refresh" variant="tonal" @click="loadMore(true)">
        刷新
      </v-btn>
    </template>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TPostcard from "@comp/app/t-postcard.vue";
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import { useBoxReachBottom } from "@hooks/reachBottom.js";
import painterReq from "@req/painterReq.js";
import useUserStore from "@store/user.js";
import { openCommunityProfile } from "@utils/community/profile.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { ref, shallowRef, useId, useTemplateRef, watch } from "vue";

const { cookie } = storeToRefs(useUserStore());

const listEl = useTemplateRef<HTMLElement>("listRef");
const { isReachBottom } = useBoxReachBottom(listEl);

const visible = defineModel<boolean>();
const titleId = useId();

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
.vp-of-overlay {
  :deep(.tolp-icon) {
    width: auto;
    height: auto;
    border-radius: 0;
    background: none;
  }
}

.vp-of-icon {
  width: 32px;
  height: 32px;
  border-radius: 8px;
  object-fit: cover;
}

.vp-of-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.vp-of-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.vp-of-sub {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.vp-of-list {
  position: relative;
  display: flex;
  width: 100%;
  max-height: 440px;
  box-sizing: border-box;
  flex-direction: column;
  padding-right: 4px;
  overflow-y: auto;
  row-gap: 10px;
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
