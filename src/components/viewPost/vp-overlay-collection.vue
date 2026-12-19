<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    blurVal="8px"
    closeAriaLabel="关闭合集帖子列表"
    contentMaxHeight="none"
    panelWidth="480px"
  >
    <template #header>
      <div class="tpoc-heading">
        <h2 :id="titleId" class="tpoc-title">
          <button class="tpoc-title-btn" title="打开合集主页" type="button" @click="toCollection">
            {{ props.collection.collection_title }}
          </button>
        </h2>
        <span class="tpoc-sub">
          ID {{ props.collection.collection_id }}
          <template v-if="postList.length > 0">· 共 {{ postList.length }} 篇</template>
        </span>
      </div>
    </template>
    <div ref="postListRef" class="tpoc-list">
      <div v-if="postList.length === 0" class="tpoc-load">
        <v-progress-circular color="var(--tgc-od-blue)" indeterminate size="24" />
        <span>正在加载合集帖子…</span>
      </div>
      <TPostcard
        v-for="(post, index) in postList"
        :key="post.post.post_id"
        :class="{ selected: index === props.collection.cur - 1 }"
        :post
        class="tpoc-item"
        @user-click="toUserProfile"
      />
    </div>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TPostcard from "@comp/app/t-postcard.vue";
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import bbsReq from "@req/bbsReq.js";
import postReq from "@req/postReq.js";
import { openCommunityCollection, openCommunityProfile } from "@utils/community/profile.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { nextTick, onMounted, shallowRef, useId, useTemplateRef, watch } from "vue";

type TpoCollectionProps = { collection: TGApp.BBS.Post.Collection; gid: number };

const props = defineProps<TpoCollectionProps>();
const visible = defineModel<boolean>();
const titleId = useId();
const info = shallowRef<TGApp.BBS.Collection.InfoRes>();
const postList = shallowRef<Array<TGApp.BBS.Post.FullData>>([]);
const postListEl = useTemplateRef<HTMLDivElement>("postListRef");

watch(
  () => [visible.value, postList.value],
  async () => {
    if (visible.value && postList.value.length > 0) {
      await nextTick();
      if (postListEl.value === null) return;
      const selectedEl = document.querySelector<HTMLDivElement>(".tpoc-item.selected");
      if (selectedEl === null) return;
      postListEl.value.scrollTo({
        top: selectedEl.offsetTop,
        behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches
          ? "instant"
          : "smooth",
      });
    }
  },
);

onMounted(async () => await Promise.all([refreshInfo(), refreshPosts()]));

async function refreshInfo(): Promise<void> {
  let infoResp: TGApp.BBS.Collection.InfoResp | undefined;
  try {
    infoResp = await bbsReq.collection(props.collection.collection_id, props.gid);
    if (infoResp.retcode !== 0) {
      await TGLogger.Warn(
        `[vp-overlay-collection] 获取合集信息失败：[${infoResp.retcode}] ${infoResp.message}`,
      );
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取合集信息失败：${errMsg}`);
    await TGLogger.Error(`[vp-overlay-collection] 获取合集信息异常：${errMsg}`);
    return;
  }
  info.value = infoResp.data;
}

async function refreshPosts(): Promise<void> {
  let resp: TGApp.BBS.Collection.PostsResp | undefined;
  try {
    resp = await postReq.collection(props.collection.collection_id);
    if (resp.retcode !== 0) {
      showSnackbar.error(`获取合集帖子失败：[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(
        `[VpOverlayCollection] 获取合集帖子失败：[${resp.retcode}] ${resp.message}`,
      );
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取合集帖子失败：${errMsg}`);
    await TGLogger.Error(`[VpOverlayCollection] 获取合集帖子异常`);
    await TGLogger.Error(`[VpOverlayCollection] ${e}`);
    return;
  }
  postList.value = resp.data.posts;
}

async function toCollection(): Promise<void> {
  if (!info.value) await refreshInfo();
  if (!info.value) {
    showSnackbar.error("无法获取合集信息，请稍后重试");
    return;
  }
  try {
    await openCommunityCollection(
      info.value.author_info.uid,
      props.collection.collection_id,
      props.gid,
    );
    visible.value = false;
  } catch (cause) {
    showSnackbar.error(`打开合集失败：${TGHttps.getErrMsg(cause)}`);
  }
}

async function toUserProfile(user: TGApp.BBS.Post.User, gid: number): Promise<void> {
  await openCommunityProfile(user.uid, gid);
}
</script>
<style lang="scss" scoped>
.tpoc-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.tpoc-title {
  margin: 0;
  line-height: 24px;
}

.tpoc-title-btn {
  padding: 0;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--common-text-title);
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
  text-align: left;

  &:hover {
    text-decoration: underline;
  }

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.tpoc-sub {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.tpoc-list {
  position: relative;
  display: flex;
  width: 100%;
  max-height: 440px;
  box-sizing: border-box;
  flex-direction: column;
  padding-right: 4px;
  overflow-y: auto;
  row-gap: 12px;
}

.tpoc-load {
  display: flex;
  width: 100%;
  min-height: 120px;
  align-items: center;
  justify-content: center;
  color: var(--box-text-4);
  column-gap: 8px;
  font-size: 13px;
}

.tpoc-item {
  height: fit-content;
  flex-shrink: 0;

  &.selected {
    border-color: var(--tgc-od-orange);
    background-color: var(--box-bg-2);
    color: var(--box-text-2);
    cursor: default;
  }
}
</style>
