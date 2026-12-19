<template>
  <TSwitchTheme />
  <TPinWin />
  <TPostWidth />
  <VpBtnCollect
    :data="postData"
    :miyousheCollected="isCollected"
    :miyousheLoading="isCollecting"
    :miyoushe="isMiyousheCollect"
    :modelValue="postId"
    @miyoushe-toggle="tryCollect"
  />
  <VpBtnDownload v-if="postData" :source="postData" :nodes="renderPost" />
  <TShareBtn :scale="postViewWide ? 1.5 : 2" :title="shareTitle" selector=".tp-post-body" />
  <VpBtnReply v-if="postData" :gid="postData.post.game_id" :post-id="postData.post.post_id" />
  <VpPostActions v-if="postData" :source="postData" @deleted="handlePostDeleted" />
  <div v-if="postData" class="tp-post-body">
    <div class="tp-post-info">
      <button class="tp-post-version" title="查看帖子 JSON" type="button" @click="openJson()">
        PostID：{{ postId }} | Render by TeyvatGuide v{{ appVersion }}
      </button>
      <div class="tp-post-meta">
        <div class="mpm-icons">
          <TMiImg
            :src="getGameIcon(postData?.forum?.game_id || postData.post.game_id)"
            alt="gameIcon"
            title="点击前往资讯页面"
            @click="toGame(postData?.forum?.game_id || postData.post.game_id)"
          />
          <div
            v-if="postData.forum"
            class="mpm-forum"
            title="点击前往版块页面"
            @click="toForum(postData.forum)"
          >
            <TMiImg :ori="true" :src="postData.forum.icon" alt="forumIcon" />
            <span>{{ postData.forum.name }}</span>
          </div>
        </div>
        <template v-if="postViewWide">
          <div :title="`浏览数：${formatStat(postData?.stat?.view_num)}`" class="mpm-item">
            <v-icon size="16">mdi-eye</v-icon>
            <span>{{ formatStat(postData?.stat?.view_num) }}</span>
          </div>
          <div
            :class="{ like: isMiyousheCollect && isCollected }"
            :title="`收藏数：${formatStat(postData?.stat?.bookmark_num)}`"
            class="mpm-item"
            @click="tryCollect()"
          >
            <v-icon size="16">mdi-star</v-icon>
            <span>{{ formatStat(postData?.stat?.bookmark_num) }}</span>
          </div>
          <div :title="`回复数：${formatStat(postData?.stat?.reply_num)}`" class="mpm-item">
            <v-icon size="16">mdi-comment</v-icon>
            <span>{{ formatStat(postData?.stat?.reply_num) }}</span>
          </div>
          <TpPostLike
            :count="postData.stat?.like_num ?? 0"
            :gameId="postData.post.game_id"
            :iconSize="16"
            :postId="postData.post.post_id"
            :upvoteStats="postData.stat?.post_upvote_stat"
            :upvoteType="postData.self_operation?.upvote_type"
            class="mpm-item"
            @changed="handleLikeChanged"
          />
          <div :title="`转发数：${formatStat(postData?.stat?.forward_num)}`" class="mpm-item">
            <v-icon size="16">mdi-share-variant</v-icon>
            <span>{{ formatStat(postData?.stat?.forward_num) }}</span>
          </div>
        </template>
      </div>
      <TpAvatar
        v-if="postData.user"
        :data="postData.user"
        position="right"
        style="cursor: pointer"
        @click="handleUser(postData.user)"
      />
    </div>
    <div class="tp-post-divider" />
    <button class="tp-post-title" type="button" @click="toPost()">
      <span v-if="postData.post.post_status.is_official" class="mpt-official">官</span>
      <TpTitle :text="postData.post.subject" />
    </button>
    <!-- 一些附加信息，比如 topic、collection 等 -->
    <div class="tp-post-extra">
      <div
        v-if="postData.contribution_act"
        :title="`投稿活动：${postData.contribution_act.title}`"
        class="tp-post-contribution"
        @click="toAct()"
      >
        <v-icon size="10">mdi-party-popper</v-icon>
        <span>{{ postData.contribution_act.title }}</span>
      </div>
      <div
        v-if="postData.collection"
        :title="`合集ID：${postData.collection.collection_id}`"
        class="tp-post-collection"
        @click="showOverlayC()"
      >
        <v-icon size="10">mdi-widgets</v-icon>
        <span>{{ postData.collection.collection_title }}</span>
        <span>{{ postData.collection.cur }}/{{ postData.collection.total }}</span>
      </div>
      <div
        v-for="(tag, idx) in postData.recommend_reason?.tags"
        :key="idx"
        class="tp-post-reason"
        title="推荐理由"
      >
        <v-icon size="10">mdi-lightbulb-on</v-icon>
        <span>{{ tag.text }}</span>
      </div>
      <TpcTag
        v-for="topic in postData.topics"
        :key="topic.id"
        :interactive="true"
        :tag="topic.name"
        class="tp-post-topic"
        @click="toTopic(topic)"
      />
    </div>
    <div v-if="!postViewWide" class="tp-post-data">
      <div :title="`浏览数：${formatStat(postData?.stat?.view_num)}`" class="mpm-item">
        <v-icon size="16">mdi-eye</v-icon>
        <span>{{ formatStat(postData?.stat?.view_num) }}</span>
      </div>
      <div
        :class="{ like: isMiyousheCollect && isCollected }"
        :title="`收藏数：${formatStat(postData?.stat?.bookmark_num)}`"
        class="mpm-item"
        @click="tryCollect()"
      >
        <v-icon size="16">mdi-star</v-icon>
        <span>{{ formatStat(postData?.stat?.bookmark_num) }}</span>
      </div>
      <div :title="`回复数：${formatStat(postData?.stat?.reply_num)}`" class="mpm-item">
        <v-icon size="16">mdi-comment</v-icon>
        <span>{{ formatStat(postData?.stat?.reply_num) }}</span>
      </div>
      <TpPostLike
        :count="postData.stat?.like_num ?? 0"
        :gameId="postData.post.game_id"
        :iconSize="16"
        :postId="postData.post.post_id"
        :upvoteStats="postData.stat?.post_upvote_stat"
        :upvoteType="postData.self_operation?.upvote_type"
        class="mpm-item"
        @changed="handleLikeChanged"
      />
      <div :title="`转发数：${formatStat(postData?.stat?.forward_num)}`" class="mpm-item">
        <v-icon size="16">mdi-share-variant</v-icon>
        <span>{{ formatStat(postData?.stat?.forward_num) }}</span>
      </div>
    </div>
    <div class="tp-post-subtitle">
      <span :title="`更新于:${getDate(postData.post.updated_at)}`">
        创建于:{{ getDate(postData.post.created_at) }}
      </span>
      <span>分享于:{{ getDate(shareTime) }}</span>
      <span v-if="postData.post.republish_authorization !== 0" class="tp-post-copyright">
        <v-icon size="16">mdi-copyright</v-icon>
        <span>{{ getRepublishAuthorization(postData.post.republish_authorization) }}</span>
      </span>
      <span v-if="postData.post.post_extra?.minos_aigc_info?.is_aigc" class="tp-post-aigc">
        <v-icon size="16">mdi-robot</v-icon>
        <span>疑似含AI生成内容，请谨慎甄别</span>
      </span>
    </div>
    <TpParser v-model:data="renderPost" />
  </div>
  <div v-else-if="postDeleted" class="tp-post-deleted">
    <v-icon size="28">mdi-delete-outline</v-icon>
    <span>帖子已删除</span>
  </div>
  <VpOverlayCollection
    v-if="postData?.collection && postData"
    v-model="showCollection"
    :collection="postData.collection"
    :gid="postData.post.game_id"
  />
  <VpOverlayUser v-if="postData" v-model="showUser" :gid="postData.post.game_id" :uid="curUid" />
</template>
<script lang="ts" setup>
import TMiImg from "@comp/app/t-mi-img.vue";
import TPinWin from "@comp/app/t-pinWin.vue";
import TPostWidth from "@comp/app/t-postWidth.vue";
import TShareBtn from "@comp/app/t-shareBtn.vue";
import TSwitchTheme from "@comp/app/t-switchTheme.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import TpAvatar from "@comp/viewPost/tp-avatar.vue";
import TpParser from "@comp/viewPost/tp-parser.vue";
import TpPostLike from "@comp/viewPost/tp-post-like.vue";
import TpTitle from "@comp/viewPost/tp-title.vue";
import TpcTag from "@comp/viewPost/tpc-tag.vue";
import VpBtnCollect from "@comp/viewPost/vp-btn-collect.vue";
import VpBtnDownload from "@comp/viewPost/vp-btn-download.vue";
import VpBtnReply from "@comp/viewPost/vp-btn-reply.vue";
import VpOverlayCollection from "@comp/viewPost/vp-overlay-collection.vue";
import VpOverlayUser from "@comp/viewPost/vp-overlay-user.vue";
import VpPostActions from "@comp/viewPost/vp-post-actions.vue";
import bbsEnum from "@enum/bbs.js";
import { useTauriListeners } from "@hooks/useTauriListeners.js";
import communityReq from "@req/communityReq.js";
import miscReq from "@req/miscReq.js";
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import useUserStore from "@store/user.js";
import { app, webviewWindow } from "@tauri-apps/api";
import { emit, type Event, listen } from "@tauri-apps/api/event";
import { getLTokenCookie } from "@utils/account/accountCookie.js";
import { parseLink, parsePost } from "@utils/app/linkParser.js";
import TGClient from "@utils/app/TGClient.js";
import { createTGWindow } from "@utils/app/TGWindow.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onBeforeMount, onMounted, onUnmounted, ref, shallowRef, triggerRef } from "vue";
import { useRoute } from "vue-router";

const appStore = useAppStore();
const { incognito, postViewWide } = storeToRefs(appStore);
const { gameList } = storeToRefs(useBBSStore());
const { cookie } = storeToRefs(useUserStore());

const appVersion = ref<string>();
const postId = Number(useRoute().params.post_id);
const showCollection = ref<boolean>(false);
const isCollected = ref<boolean>(false);
const isCollecting = ref<boolean>(false);
const shareTime = ref<number>(Math.floor(Date.now() / 1000));
const curUid = ref<string>("");
const showUser = ref<boolean>(false);
const renderPost = shallowRef<Array<TGApp.BBS.SctPost.Base>>([]);
const postData = shallowRef<TGApp.BBS.Post.FullData>();
const postDeleted = ref<boolean>(false);
const viewWidth = computed<string>(() => (postViewWide.value ? "800px" : "400px"));
const shareTitle = computed<string>(() =>
  postViewWide.value ? `Post_${postId}` : `Post_Thin_${postId}`,
);
const isMiyousheCollect = computed<boolean>(() => !incognito.value && cookie.value !== undefined);
const track = useTauriListeners();

// eslint-disable-next-line no-undef
let shareTimer: NodeJS.Timeout | null = null;

function getGameIcon(gameId: number): string {
  const find = gameList.value.find((item) => item.id === gameId);
  if (find) return find.app_icon;
  return "/platforms/mhy/mys.webp";
}

onBeforeMount(async () => {
  await track(listen<void>("switchIncognito", () => window.location.reload()));
  await track(
    listen<boolean>("switchHideUid", (e: Event<boolean>) => {
      appStore.setHideUid(e.payload);
    }),
  );
  await track(
    listen<string>("userMention", (e: Event<string>) => {
      if (e.payload !== curUid.value) curUid.value = e.payload;
      if (showCollection.value) showCollection.value = false;
      showUser.value = true;
    }),
  );
});

onMounted(async () => {
  await showLoading.start(`正在加载帖子数据`);
  appVersion.value = await app.getVersion();
  if (!postId) {
    await showLoading.empty("PostID 不存在");
    await webviewWindow.getCurrentWebviewWindow().setTitle("未找到数据");
    await TGLogger.Error("[t-post][onMounted] PostID 不存在");
    return;
  }
  await showLoading.update(`帖子ID: ${postId}`);
  let ck: undefined | TGApp.App.Account.LoginCookie = undefined;
  if (cookie.value && incognito.value === false) {
    ck = getLTokenCookie(cookie.value);
  }
  try {
    let resp = await postReq.post(postId, ck);
    if (<number>resp.retcode === 1034) {
      await TGLogger.Info(`[t-post][${postId}][onMounted] 触发 1034 验证`);
      await showLoading.update("需要完成极验验证");
      const signCookie: TGApp.App.Account.SignCookie = cookie.value
        ? { stoken: cookie.value.stoken, stuid: cookie.value.stuid, mid: cookie.value.mid }
        : { stoken: "", stuid: "", mid: "" };
      const challenge = await miscReq.challenge(signCookie);
      if (challenge === false) {
        await showLoading.empty("数据加载失败", "[1034] 验证未完成");
        showSnackbar.error("验证未完成，无法加载帖子");
        await webviewWindow.getCurrentWebviewWindow().setTitle(`Post_${postId} 验证未完成`);
        return;
      }
      await showLoading.update("验证成功，正在重新加载帖子");
      resp = await postReq.post(postId, ck, challenge);
    }
    if (resp.retcode !== 0) {
      await showLoading.empty("数据加载失败", `[${resp.retcode}]${resp.message}`);
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      await webviewWindow.getCurrentWebviewWindow().setTitle(`Post_${postId} ${resp.message}`);
      await TGLogger.Warn(`[t-post][${postId}][onMounted] ${resp.retcode}: ${resp.message}`);
      return;
    }
    postData.value = resp.data.post;
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.empty("数据加载失败", errMsg);
    showSnackbar.error(errMsg);
    await webviewWindow.getCurrentWebviewWindow().setTitle(`Post_${postId} ${errMsg}`);
    await TGLogger.Error(`[t-post][${postId}][onMounted] ${errMsg}`);
    return;
  }
  console.log(postData.value);
  isCollected.value = postData.value.self_operation?.is_collected ?? false;
  if (incognito.value) await syncDynamic();
  await showLoading.update("正在渲染数据");
  renderPost.value = await getRenderPost(postData.value);
  await webviewWindow
    .getCurrentWebviewWindow()
    .setTitle(`Post_${postId} ${postData.value.post.subject}`);
  await TGLogger.Info(`[t-post][${postId}][onMounted] ${postData.value.post.subject}`);
  const isDev = useAppStore().devMode ?? false;
  if (isDev) await openJson();
  if (shareTimer !== null) {
    clearInterval(shareTimer);
    shareTimer = null;
  }
  shareTimer = setInterval(getShareTimer, 1000);
  await showLoading.end();
});

onUnmounted(() => {
  if (shareTimer !== null) {
    clearInterval(shareTimer);
    shareTimer = null;
  }
});

function handlePostDeleted(): void {
  postData.value = undefined;
  renderPost.value = [];
  postDeleted.value = true;
  showCollection.value = false;
  showUser.value = false;
  showSnackbar.success("帖子已删除");
}

async function openJson(): Promise<void> {
  // @ts-expect-error import.meta
  if (import.meta.env.MODE === "production") {
    await toPost();
    return;
  }
  await createPostJson(postId);
}

function getShareTimer(): void {
  shareTime.value = Math.floor(Date.now() / 1000);
}

function showOverlayC() {
  if (showUser.value) showUser.value = false;
  showCollection.value = true;
}

function getDate(date: number): string {
  return new Date(date * 1000).toLocaleString().replace(/\//g, "-");
}

function formatStat(value?: number): string {
  return value === undefined ? "" : fmtUtil.num(value);
}

function getRepublishAuthorization(type: number): string {
  switch (type) {
    case 1:
      return "已开启创作声明，禁止转载或摘编";
    case 2:
      return "已开启创作声明，允许规范转载";
    default:
      return "未知";
  }
}

async function getRenderPost(
  data: TGApp.BBS.Post.FullData,
): Promise<Array<TGApp.BBS.SctPost.Base>> {
  if (
    data.post.view_type === bbsEnum.post.viewType.NORMAL ||
    data.post.view_type === bbsEnum.post.viewType.VOD
  ) {
    return JSON.parse(data.post.structured_content);
  }
  if (data.post.view_type === bbsEnum.post.viewType.PIC) {
    return await parsePostPic(data);
  }
  if (data.post.view_type === bbsEnum.post.viewType.UGC) {
    return parsePostUgc(data.post);
  }
  const postContent = data.post.content;
  let jsonParse: string;
  if (postContent.startsWith("<")) {
    jsonParse = data.post.structured_content;
  } else {
    try {
      jsonParse = JSON.stringify(await parsePostPic(data));
    } catch (e) {
      if (e instanceof SyntaxError) {
        await TGLogger.Warn(`[t-post][${postId}] ${e.name}: ${e.message}`);
      }
      jsonParse = data.post.structured_content;
    }
  }
  const res = JSON.parse(jsonParse);
  if (!Array.isArray(res) && !res.insert) return [res];
  return res;
}

async function parsePostPic(
  fullData: TGApp.BBS.Post.FullData,
): Promise<Array<TGApp.BBS.SctPost.Base>> {
  const content = fullData.post.content;
  const data: TGApp.BBS.SctPost.Pic = JSON.parse(content);
  const result: Array<TGApp.BBS.SctPost.Base> = [];
  for (const key of Object.keys(data)) {
    switch (key) {
      case "describe":
        result.push({ insert: data.describe });
        break;
      case "imgs":
        for (const img of data.imgs) {
          const imgFind = fullData.image_list.find((i) => i.url === img);
          if (!imgFind) {
            result.push({ insert: { image: img } });
          } else result.push({ insert: { image: imgFind } });
        }
        break;
      case "link_card_ids":
        if (!data.link_card_ids) break;
        for (const item of data.link_card_ids) {
          const dataFind = postData.value?.link_card_list.find((card) => card.card_id === item);
          if (dataFind) result.push({ insert: { link_card: dataFind } });
          else {
            await TGLogger.Warn(`[t-post][${postId}][parseContent] link_card_ids: ${item} 未找到`);
          }
        }
        break;
      default:
        await TGLogger.Warn(`[t-post][${postId}][parseContent] Unknown key: ${key}`);
        // @ts-expect-error unknown key
        result.push({ insert: data[key] });
        break;
    }
  }
  return result;
}

function parsePostUgc(post: TGApp.BBS.Post.Post): Array<TGApp.BBS.SctPost.Base> {
  const data: TGApp.BBS.SctPost.Ugc = JSON.parse(post.structured_content);
  const result: Array<TGApp.BBS.SctPost.Base> = [];
  if (Array.isArray(data.text)) {
    for (const text of data.text) {
      result.push(text);
    }
    // 手动添加换行以对齐解析逻辑
    if (data.text.length > 0) result.push({ insert: "\n" });
  }
  if (Array.isArray(data.images)) {
    for (const image of data.images) {
      result.push({ insert: { image: image.image } });
    }
  }
  if (Array.isArray(data.vods)) {
    for (const vod of data.vods) {
      result.push({ insert: { vod: vod.vod } });
    }
  }
  if (Array.isArray(data.levels)) {
    for (const level of data.levels) {
      result.push({ insert: { level: level.level } });
    }
  }
  return result;
}

async function createPostJson(postId: number): Promise<void> {
  const jsonPath = `/post_detail_json/${postId}`;
  const jsonTitle = `Post_${postId}_JSON`;
  await createTGWindow(jsonPath, "Dev_JSON", jsonTitle, 960, 720, false, false);
}

async function syncDynamic(): Promise<void> {
  if (!cookie.value || !postData.value) return;
  const ck = getLTokenCookie(cookie.value);
  try {
    const resp = await postReq.dynamic([postData.value.post.post_id], ck);
    if (resp.retcode !== 0) {
      await TGLogger.Warn(`[t-post][${postId}][syncDynamic] ${resp.retcode}: ${resp.message}`);
      return;
    }
    const dynamic = resp.data.list[0];
    if (!dynamic) return;
    handleLikeChanged({
      upvoteType: dynamic.self_operation?.upvote_type ?? (dynamic.is_upvote ? "1" : "0"),
      count: dynamic.stat.like_num,
    });
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await TGLogger.Warn(`[t-post][${postId}][syncDynamic] ${errMsg}`);
  }
}

async function tryCollect(): Promise<void> {
  if (!isMiyousheCollect.value || isCollecting.value) return;
  if (!cookie.value) {
    showSnackbar.error("请先登录");
    return;
  }
  if (!postData.value) {
    showSnackbar.error("数据未加载");
    return;
  }
  const favorite = !isCollected.value;
  const currentPost = postData.value;
  isCollecting.value = true;
  try {
    const resp = await communityReq.setPostFavorite(
      cookie.value,
      currentPost.post.post_id,
      favorite,
    );
    if (resp.retcode !== 0) {
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[t-post][tryCollect] 收藏失败：${resp.retcode} ${resp.message}`);
      return;
    }
    isCollected.value = favorite;
    if (currentPost.self_operation) currentPost.self_operation.is_collected = favorite;
    if (currentPost.stat) {
      currentPost.stat.bookmark_num = Math.max(
        0,
        currentPost.stat.bookmark_num + (favorite ? 1 : -1),
      );
    }
    triggerRef(postData);
    showSnackbar.success(favorite ? "收藏成功" : "取消收藏成功");
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`${favorite ? "收藏" : "取消收藏"}失败：${errMsg}`);
    await TGLogger.Error(`[t-post][tryCollect] 收藏异常：${errMsg}`);
  } finally {
    isCollecting.value = false;
  }
}

function handleLikeChanged(state: TGApp.BBS.Upvote.Change): void {
  const currentPost = postData.value;
  if (!currentPost) return;
  if (currentPost.stat) {
    currentPost.stat.like_num = state.count;
    if (state.upvoteStats) currentPost.stat.post_upvote_stat = state.upvoteStats;
  }
  if (currentPost.self_operation) {
    currentPost.self_operation.upvote_type = state.upvoteType;
  } else {
    currentPost.self_operation = {
      attitude: 0,
      is_collected: isCollected.value,
      upvote_type: state.upvoteType,
    };
  }
  triggerRef(postData);
}

async function toPost(): Promise<void> {
  const channel = gameList.value.find((item) => item.id === postData.value?.post.game_id);
  const link = channel
    ? `https://m.miyoushe.com/${channel.en_name}/#/article/${postId}`
    : `https://m.miyoushe.com/ys/#/article/${postId}`;
  await TGClient.open("web_thin", link);
}

async function toTopic(topic: TGApp.BBS.Post.Topic): Promise<void> {
  const gid = postData.value?.post.game_id ?? topic.game_id;
  await emit("active_deep_link", `router?path=/posts/topic/${gid}/${topic.id}`);
}

async function toGame(gameId: number): Promise<void> {
  await emit("active_deep_link", `router?path=/news/${gameId}`);
}

async function toForum(forum: TGApp.BBS.Post.Forum): Promise<void> {
  await emit("active_deep_link", `router?path=/posts/forum/${forum.game_id}/${forum.id}`);
}

async function toAct(): Promise<void> {
  if (!postData.value || !postData.value.external_link) return;
  const link = postData.value.external_link.external_link;
  const isPost = await parsePost(link);
  if (isPost !== false) {
    location.href = `/post_detail/${isPost}`;
    return;
  }
  const res = await parseLink(link, true);
  if (res === false) {
    showSnackbar.error(`未知链接:${link}`, 3000);
    return;
  }
  await TGClient.open("web_act_thin", link);
}

function handleUser(user: TGApp.BBS.Post.User): void {
  curUid.value = user.uid;
  if (showCollection.value) showCollection.value = false;
  showUser.value = true;
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

@media (prefers-reduced-motion: reduce) {
  .tp-post-body {
    transition: none;
  }
}

.tp-post-body {
  position: relative;
  width: v-bind(viewWidth); /* stylelint-disable-line value-keyword-case */
  max-width: calc(100% - 100px);
  margin: 0 auto;
  font-family: var(--font-text);
  transition: width var(--motion-duration-normal) var(--motion-ease-standard);
}

.tp-post-deleted {
  display: flex;
  width: min(800px, calc(100% - 100px));
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  margin: 48px auto;
  color: var(--box-text-3);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  gap: 8px;
}

.tp-post-title {
  position: relative;
  width: fit-content;
  padding: 0;
  border: none;
  border-radius: 4px;
  margin-bottom: 4px;
  background: transparent;
  color: var(--common-text-title);
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  text-align: left;

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.mpt-official {
  position: relative;
  align-items: center;
  justify-content: center;
  padding: 0 4px;
  border-radius: 4px;
  margin-right: 4px;
  background: var(--common-shadow-1);
  color: var(--box-text-5);
  font-size: 16px;
  text-align: center;
}

.tp-post-subtitle {
  position: relative;
  display: flex;
  width: fit-content;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-start;
  margin-top: 4px;
  margin-bottom: 4px;
  column-gap: 8px;
  font-size: 12px;
  opacity: 0.8;
}

.tp-post-copyright,
.tp-post-aigc {
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--common-text-title);
  column-gap: 2px;
  font-family: var(--font-title);
  font-weight: normal;
}

.tp-post-info {
  position: relative;
  display: flex;
  align-items: v-bind("postViewWide ? 'end' : 'center'");
  justify-content: space-between;
  column-gap: 8px;
}

.tp-post-divider {
  position: relative;
  width: 100%;
  height: 1px;
  box-sizing: border-box;
  border: 1px dashed var(--common-shadow-2);
  border-radius: 1px;
  margin-top: 8px;
  background: transparent;
}

.tp-post-version {
  position: absolute;
  top: v-bind("postViewWide ? '0' : '42px'");
  left: 0;
  padding: 0;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--box-text-1);
  cursor: pointer;
  font: inherit;
  font-size: v-bind("postViewWide ? '12px' : '10px'");
  opacity: 0.3;

  &:focus-visible {
    opacity: 0.9;
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.tp-post-meta {
  display: flex;
  align-items: flex-end;
  justify-content: start;

  // flex-wrap: wrap;
  color: var(--box-text-4);
  column-gap: 8px;
  font-size: 14px;
}

.mpm-icons {
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 4px;
  cursor: pointer;

  img {
    width: 28px;
    height: 28px;
    object-fit: cover;

    &:first-child {
      border-radius: 4px;
    }
  }

  .mpm-forum {
    display: flex;
    align-items: center;
    justify-content: center;
    column-gap: 2px;

    span {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }
}

.mpm-item {
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 2px;
  opacity: 0.8;

  &.like {
    color: var(--tgc-pink-1);
  }
}

.tp-post-extra {
  position: relative;
  display: flex;
  width: fit-content;
  max-width: 100%;
  flex-wrap: wrap;
  align-items: center;
  justify-content: start;
  gap: 8px 4px;
}

.tp-post-data {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: start;
  margin-top: 4px;
  color: var(--box-text-4);
  column-gap: 8px;
  font-size: 12px;
}

.tp-post-contribution {
  @include github-styles.github-tag-dark-gen(#e06c75ff);

  display: flex;
  height: 20px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 0 6px;
  border-radius: 4px;
  column-gap: 2px;
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 12px;
  font-weight: normal;

  &:hover {
    @include github-styles.github-tag-dark-gen(#c678ddff);
  }
}

.tp-post-collection {
  @include github-styles.github-tag-dark-gen(#3572a5ff);

  display: flex;
  height: 20px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 0 4px;
  border-radius: 4px;
  column-gap: 2px;
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 12px;
  font-weight: normal;

  &:hover {
    @include github-styles.github-tag-dark-gen(#98c379ff);
  }
}

.tp-post-reason {
  @include github-styles.github-tag-dark-gen(#d19a66ff);

  display: flex;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 0 6px;
  border-radius: 4px;
  font-size: 12px;
  gap: 2px;
  user-select: none;
}

.tp-post-topic {
  font-size: 12px;
}
</style>
