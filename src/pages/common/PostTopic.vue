<!-- 话题页面 -->
<template>
  <v-app-bar>
    <template #prepend>
      <div v-if="topicInfo" :class="sidebar.collapse ? 'wide' : 'thin'" class="post-topic-top">
        <div class="post-topic-cover">
          <TMiImg :ori="true" :src="topicInfo.topic.cover" alt="cover" />
          <v-menu v-if="topicTopPosts.length > 0" location="bottom start" offset="4">
            <template #activator="{ props: menuProps }">
              <button
                v-bind="menuProps"
                aria-label="话题置顶"
                class="post-topic-pinned-trigger"
                title="话题置顶"
                type="button"
              >
                <v-icon
                  aria-hidden="true"
                  class="post-topic-pinned-icon"
                  icon="mdi-pin"
                  size="12"
                />
              </button>
            </template>
            <v-list aria-label="话题置顶" class="post-topic-pinned-menu" density="compact">
              <v-list-item
                v-for="post in topicTopPosts"
                :key="post.post_id"
                @click="createPost({ postId: post.post_id, title: post.subject })"
              >
                <template #title>
                  <TpTitle
                    :single-line="true"
                    :text="post.subject || '无标题帖子'"
                    :title="post.subject || '无标题帖子'"
                  />
                </template>
              </v-list-item>
            </v-list>
          </v-menu>
        </div>
        <div class="post-topic-info">
          <span class="post-topic-title">{{ topicInfo.topic.name }}</span>
          <span :title="topicInfo.topic.desc" class="post-topic-desc">
            {{ topicInfo.topic.desc }}
          </span>
        </div>
        <div :title="`话题ID：${topicInfo.topic.id}`" class="post-topic-id">
          {{ topicInfo.topic.id }}
        </div>
      </div>
    </template>
    <template #extension>
      <TGameNav :key="disGid" :gid="disGid" style="margin-left: 8px" />
      <div class="post-topic-conf">
        <v-checkbox
          v-model="syncRefresh"
          class="post-sync-check"
          density="compact"
          hide-details
          label="同步刷新"
        />
        <v-btn-toggle
          v-model="postLayoutMode"
          :divided="false"
          :mandatory="true"
          class="post-topic-view-conf"
          color="var(--tgc-od-blue)"
          variant="outlined"
        >
          <v-btn :value="postLayout.GRID" size="small" title="网格布局">
            <v-icon size="16">mdi-view-grid</v-icon>
          </v-btn>
          <v-btn :value="postLayout.WATERFALL" size="small" title="瀑布流布局">
            <v-icon size="16">mdi-view-quilt</v-icon>
          </v-btn>
          <v-btn :value="postLayout.LIST" size="small" title="列表布局">
            <v-icon size="20">mdi-view-list</v-icon>
          </v-btn>
        </v-btn-toggle>
      </div>
    </template>
    <div class="post-topic-switch">
      <v-select
        :modelValue="curGid"
        :disabled="isReq"
        :items="games"
        :label="gidLabel"
        class="post-switch-item"
        density="compact"
        hide-details
        item-title="name"
        item-value="id"
        variant="outlined"
        @update:model-value="changeGame"
      >
        <template #selection="{ item }">
          <div class="select-item main">
            <img
              v-if="item.icon"
              :alt="item.name"
              :src="item.icon"
              :title="item.name"
              class="icon"
            />
            <span>{{ item.name }}</span>
          </div>
        </template>
        <template #item="{ props, item }">
          <div :class="{ selected: item.id === curGid }" class="select-item sub" v-bind="props">
            <img
              v-if="item.icon"
              :alt="item.name"
              :src="item.icon"
              :title="item.name"
              class="icon"
            />
            <span>{{ item.name }}</span>
          </div>
        </template>
      </v-select>
      <v-select
        :modelValue="curSortType"
        :disabled="isReq"
        :items="sortList"
        :label="sortLabel"
        class="post-switch-item"
        density="compact"
        hide-details
        item-title="text"
        item-value="value"
        variant="outlined"
        @update:model-value="changeSort"
      />
      <v-text-field
        v-model="search"
        :clearable="true"
        :hide-details="true"
        append-inner-icon="mdi-magnify"
        autocomplete="off"
        class="post-switch-item"
        density="compact"
        label="请输入帖子 ID 或搜索词"
        variant="outlined"
        @click:append-inner="searchPost"
        @keyup.enter="searchPost"
      />
      <v-menu v-if="publishTypes.length > 0" location="bottom start" offset="4">
        <template #activator="{ props: menuProps }">
          <v-btn
            v-bind="menuProps"
            class="post-topic-btn"
            prepend-icon="mdi-pencil-plus-outline"
            variant="elevated"
          >
            发布
          </v-btn>
        </template>
        <v-list aria-label="选择发布类型" class="post-publish-menu" density="compact" lines="two">
          <v-list-item
            v-for="item in publishTypes"
            :key="item.value"
            :prepend-icon="item.icon"
            :subtitle="item.desc"
            :title="item.title"
            @click="newPost(item.value)"
          />
        </v-list>
      </v-menu>
      <v-btn
        :loading="isReq"
        class="post-topic-btn"
        prepend-icon="mdi-refresh"
        variant="elevated"
        @click="freshPostData()"
      >
        刷新
      </v-btn>
    </div>
  </v-app-bar>
  <div
    :class="{
      grid: postLayoutMode === postLayout.GRID,
      waterfall: postLayoutMode === postLayout.WATERFALL,
    }"
    class="post-topic-grid"
  >
    <template v-if="postLayoutMode === postLayout.WATERFALL">
      <VpMasonryFlow
        :estimatedBodyHeight="POST_CARD_ESTIMATED_BODY_HEIGHT"
        :items="postFlowItems"
        :maxColumns="POST_WATERFALL_MAX_COLUMNS"
        :maxCoverHeight="POST_COVER_MAX_HEIGHT"
      >
        <template #default="{ index, width }">
          <VpPostCard
            :coverWidth="width"
            :post="posts[index]"
            @image-click="showCoverPreview"
            @user-click="handleUserClick"
          />
        </template>
      </VpMasonryFlow>
    </template>
    <template v-else>
      <div v-for="post in posts" :key="post.post.post_id">
        <TPostCard
          :listMode="postLayoutMode === postLayout.LIST"
          :post
          @user-click="handleUserClick"
        />
      </div>
    </template>
  </div>
  <VpOverlaySearch
    v-model="showSearch"
    :gid="disGid"
    :keyword="search"
    topOffset="112px"
    @user-click="handleUserClick"
  />
  <VpOverlayUser v-model="showUser" :gid="disGid" :uid="curUid" />
  <Teleport to="body">
    <VpOverlayImage
      v-if="previewCover && previewImage"
      :key="previewCover.url"
      v-model="showImage"
      :format="previewFormat"
      :image="previewImage"
      :link="previewCover.url"
      :ori="true"
      :thumbnail="previewCover.thumbnail"
      style="z-index: calc(var(--tgi-loading) - 1)"
    />
  </Teleport>
</template>
<script lang="ts" setup>
import TGameNav from "@comp/app/t-gameNav.vue";
import TMiImg from "@comp/app/t-mi-img.vue";
import TPostCard from "@comp/app/t-postcard.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import type { TpImage } from "@comp/viewPost/tp-image.vue";
import TpTitle from "@comp/viewPost/tp-title.vue";
import VpMasonryFlow from "@comp/viewPost/vp-masonry-flow.vue";
import VpOverlayImage from "@comp/viewPost/vp-overlay-image.vue";
import VpOverlaySearch from "@comp/viewPost/vp-overlay-search.vue";
import VpOverlayUser from "@comp/viewPost/vp-overlay-user.vue";
import VpPostCard from "@comp/viewPost/vp-post-card.vue";
import bbsEnum from "@enum/bbs.js";
import { usePageReachBottom } from "@hooks/reachBottom.js";
import postReq from "@req/postReq.js";
import topicReq from "@req/topicReq.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import useCommunityBrowsingStore from "@store/communityBrowsing.js";
import useUserStore from "@store/user.js";
import { createPost } from "@utils/app/TGWindow.js";
import { parseBrowsingId, resolveBrowsingOption } from "@utils/bbs/browsing.js";
import type { MasonryItem } from "@utils/bbs/forumRankMasonry.js";
import { POST_COVER_MAX_HEIGHT, getPostCoverRatio } from "@utils/bbs/postCover.js";
import { getPostImageDisplayFormat, getPostImageDisplayUrl } from "@utils/bbs/postImage.js";
import { postLayout } from "@utils/bbs/postLayout.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef, watch } from "vue";
import { useRoute, useRouter } from "vue-router";

type SortSelect<T extends number = number> = { text: string; value: T };
type PostMiniData = { isLast: boolean; lastId: string };
type GameList = TGApp.BBS.Topic.GameInfo & { icon?: string };
type PublishType = { value: 1 | 2; title: string; desc: string; icon: string };

const POST_CARD_ESTIMATED_BODY_HEIGHT = 210;
const POST_WATERFALL_MAX_COLUMNS = 5;

// 简单封装选项生成
const genSortOrderItem = (
  sort: TGApp.BBS.Post.PostTopicSortTypeEnum,
): SortSelect<TGApp.BBS.Post.PostTopicSortTypeEnum> => ({
  text: bbsEnum.post.topicSortTypeDesc(sort),
  value: sort,
});

const route = useRoute();
const router = useRouter();

const { isReachBottom } = usePageReachBottom();
const { sidebar, postLayoutMode } = storeToRefs(useAppStore());
const { gameList } = storeToRefs(useBBSStore());
const { recentGid, topicSortType } = storeToRefs(useCommunityBrowsingStore());
const { cookie, uid } = storeToRefs(useUserStore());

const curGid = ref<number>(0);
const disGid = ref<number>(0);
const curSortType = ref<TGApp.BBS.Post.PostTopicSortTypeEnum>(bbsEnum.post.topicSortType.LATEST);
const curTopic = ref<string>("");

const gidLabel = ref<string>("分区");
const sortLabel = ref<string>("排序");

const search = ref<string>("");
const showSearch = ref<boolean>(false);
const curUid = ref<string>("");
const showUser = ref<boolean>(false);
const showImage = ref<boolean>(false);
const previewCover = shallowRef<TGApp.BBS.Post.CoverPreview>();
const previewFormat = ref<string>("png");

const isReq = ref<boolean>(false);
const firstLoad = ref<boolean>(false);
const syncRefresh = ref<boolean>(true);
const hasPendingChange = ref<boolean>(false);
let hasPendingRouteChange = false;
let appliedRoute = "";
const postRaw = shallowRef<PostMiniData>({ isLast: false, lastId: "" });
const topicInfo = shallowRef<TGApp.BBS.Topic.InfoRes>();
const topicTopPosts = computed(() => topicInfo.value?.top_posts ?? []);
const posts = shallowRef<Array<TGApp.BBS.Post.FullData>>([]);
const postFlowItems = computed<Array<MasonryItem>>(() =>
  posts.value.map((post) => ({ id: post.post.post_id, ratio: getPostCoverRatio(post) })),
);
const previewImage = computed<TpImage | undefined>(() => {
  const cover = previewCover.value;
  if (!cover) return undefined;
  return {
    insert: { image: cover.url },
    attributes:
      cover.width > 0 && cover.height > 0
        ? { width: cover.width, height: cover.height }
        : undefined,
  };
});
const games = computed<Array<GameList>>(() =>
  (topicInfo.value?.game_info_list ?? []).map((item) => ({
    ...item,
    icon: gameList.value.find((game) => game.id === item.id)?.app_icon,
  })),
);
const curGame = computed<GameList | undefined>(() =>
  games.value.find((game) => game.id === curGid.value),
);
const sortList = computed<Array<SortSelect<TGApp.BBS.Post.PostTopicSortTypeEnum>>>(() => {
  if (!topicInfo.value) return [];
  let sortArr: ReadonlyArray<TGApp.BBS.Post.PostTopicSortTypeEnum>;
  if (!topicInfo.value.good_post_exist) {
    sortArr = [bbsEnum.post.topicSortType.LATEST, bbsEnum.post.topicSortType.HOT];
  } else {
    sortArr = [
      bbsEnum.post.topicSortType.LATEST,
      bbsEnum.post.topicSortType.HOT,
      bbsEnum.post.topicSortType.FEATURED,
    ];
  }
  return sortArr.map(genSortOrderItem);
});
const publishGid = computed<number>(() =>
  curGid.value > 0 ? curGid.value : (curGame.value?.id ?? 0),
);
const canWrite = computed<boolean>(
  () => !!uid.value && cookie.value?.ltuid_v2 === uid.value && !!cookie.value?.ltoken_v2.trim(),
);
const publishTypes = computed<Array<PublishType>>(() => {
  if (publishGid.value <= 0) return [];
  const types = topicInfo.value?.topic.view_type ?? [];
  const items: Array<PublishType> = [];
  if (types.includes(1)) {
    items.push({
      value: 1,
      title: "发布长文",
      desc: "自动带入当前话题，可选择关联版块",
      icon: "mdi-text-box-plus-outline",
    });
  }
  if (types.includes(2)) {
    items.push({
      value: 2,
      title: "发布图文",
      desc: "自动带入当前话题，以图片列表发布",
      icon: "mdi-image-plus-outline",
    });
  }
  return items;
});

onMounted(() => void loadRoute());

watch([() => route.fullPath, isReq], () => void loadRoute());

watch(
  () => isReachBottom.value,
  async () => {
    if (!isReachBottom.value || !firstLoad.value) return;
    if (!syncRefresh.value && hasPendingChange.value) {
      await freshPostData();
    } else {
      await loadMore();
    }
  },
);
watch(
  () => syncRefresh.value,
  async (newVal, oldVal) => {
    if (!syncRefresh.value) {
      gidLabel.value = `分区-${curGame.value?.name ?? ""}`;
      sortLabel.value = `排序-${getSortLabel(curSortType.value)}`;
    }
    if (syncRefresh.value) {
      gidLabel.value = "分区";
      sortLabel.value = "排序";
    }
    if (!oldVal && newVal && hasPendingChange.value) {
      await freshPostData();
    }
  },
);

async function loadRoute(): Promise<void> {
  const routePath = route.fullPath;
  if (isReq.value || route.name !== "话题" || routePath === appliedRoute) return;
  appliedRoute = routePath;
  hasPendingRouteChange = false;
  hasPendingChange.value = false;
  const gid = parseBrowsingId(route.query.gid) ?? parseBrowsingId(route.params.gid);
  const { topic } = route.query;
  const routeTopic = typeof topic === "string" && topic ? topic : route.params.topic;
  const topicId = typeof routeTopic === "string" && routeTopic ? routeTopic : "0";
  if (topicId !== curTopic.value || !topicInfo.value) {
    firstLoad.value = false;
    posts.value = [];
    topicInfo.value = undefined;
    curTopic.value = topicId;
    await loadTopicInfo(gid, topicId);
    if (!topicInfo.value || route.fullPath !== routePath) return;
  }
  const defaultGid = topicInfo.value.topic.default_game_id;
  curGid.value =
    resolveBrowsingOption(games.value, (game) => game.id, gid, recentGid.value, defaultGid)?.id ??
    gid ??
    defaultGid;
  curSortType.value =
    resolveBrowsingOption(sortList.value, (option) => option.value, topicSortType.value)?.value ??
    bbsEnum.post.topicSortType.LATEST;
  await freshPostData();
  firstLoad.value = true;
}

async function loadTopicInfo(gid: number | undefined, topicId: string): Promise<void> {
  isReq.value = true;
  await showLoading.start(`正在加载话题${topicId}信息`);
  try {
    let info = await topicReq.info(String(gid ?? 0), topicId);
    if (info.retcode !== 0 && gid) info = await topicReq.info("0", topicId);
    if (info.retcode !== 0) {
      showSnackbar.error(`[${info.retcode}] ${info.message}`);
      await TGLogger.Warn(`[PostTopic] 获取话题信息失败：[${info.retcode}] ${info.message}`);
      return;
    }
    topicInfo.value = info.data;
  } catch (e) {
    showSnackbar.error(`获取话题信息失败：${TGHttps.getErrMsg(e)}`);
    await TGLogger.Error(`[PostTopic] 获取话题信息异常：${e}`);
  } finally {
    await showLoading.end();
    isReq.value = false;
  }
}

async function changeGame(gid: number): Promise<void> {
  const game = games.value.find((item) => item.id === gid);
  if (!game || !firstLoad.value || isReq.value) return;
  if (gid > 0) recentGid.value = gid;
  if (gid === curGid.value) return;
  curGid.value = gid;
  hasPendingRouteChange = true;
  await applyFilterChange(`已将分区切换到 ${game.name}`);
}

async function changeSort(sort: TGApp.BBS.Post.PostTopicSortTypeEnum): Promise<void> {
  if (!firstLoad.value || isReq.value || !sortList.value.some((option) => option.value === sort))
    return;
  topicSortType.value = sort;
  if (curSortType.value === sort) return;
  curSortType.value = sort;
  await applyFilterChange(`已将排序切换到 ${getSortLabel(sort)}`);
}

async function applyFilterChange(message: string): Promise<void> {
  if (!syncRefresh.value) {
    hasPendingChange.value = true;
    return;
  }
  await freshPostData();
  showSnackbar.success(message);
}

async function freshPostData(): Promise<void> {
  if (isReq.value) return;
  hasPendingChange.value = false;
  disGid.value = curGid.value;
  isReq.value = true;
  if (hasPendingRouteChange) {
    hasPendingRouteChange = false;
    const target = router.resolve({
      name: "话题",
      params: { gid: curGid.value, topic: curTopic.value },
      query: { ...route.query, gid: undefined, topic: undefined },
    });
    await router.push(target);
    if (route.fullPath === target.fullPath) appliedRoute = target.fullPath;
  }
  if (showSearch.value) showSearch.value = false;
  if (showUser.value) showUser.value = false;
  if (showImage.value) showImage.value = false;
  await showLoading.start(`正在加载话题${topicInfo.value?.topic.name}信息`);
  document.documentElement.scrollTo({
    top: 0,
    behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
  });
  let postList: TGApp.BBS.Topic.PostResp | undefined;
  try {
    postList = await postReq.topic(curGid.value, curTopic.value, curSortType.value);
    if (postList.retcode !== 0) {
      await showLoading.end();
      isReq.value = false;
      showSnackbar.error(`[${postList.retcode}] ${postList.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    isReq.value = false;
    showSnackbar.error(`获取帖子列表失败：${errMsg}`);
    await TGLogger.Error(`[PostTopic] 获取帖子列表异常`);
    await TGLogger.Error(`[PostTopic] ${e}`);
    return;
  }
  await showLoading.update(
    `数量：${postList.data.posts.length}，是否最后一页：${postList.data.is_last}`,
  );
  postRaw.value = {
    isLast: postList.data.is_last,
    lastId: postList.data.last_id,
  };
  posts.value = postList.data.posts;
  await showLoading.end();
  isReq.value = false;
  showSnackbar.success(`加载了 ${postList.data.posts.length} 条帖子`);
}

async function loadMore(): Promise<void> {
  if (isReq.value) return;
  isReq.value = true;
  if (showSearch.value) showSearch.value = false;
  if (showUser.value) showUser.value = false;
  if (showImage.value) showImage.value = false;
  if (postRaw.value.isLast) {
    showSnackbar.warn("已经到底了");
    isReq.value = false;
    return;
  }
  await showLoading.start(`正在刷新${topicInfo.value?.topic.name}帖子列表`);
  let resp: TGApp.BBS.Topic.PostResp | undefined;
  try {
    resp = await postReq.topic(
      curGid.value,
      curTopic.value,
      curSortType.value,
      postRaw.value.lastId,
      20,
    );
    if (resp.retcode !== 0) {
      await showLoading.end();
      isReq.value = false;
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    isReq.value = false;
    showSnackbar.error(`获取帖子列表失败：${errMsg}`);
    await TGLogger.Error(`[PostTopic] 获取帖子列表异常`);
    await TGLogger.Error(`[PostTopic] ${e}`);
    return;
  }
  await showLoading.update(`数量：${resp.data.posts.length}，是否最后一页：${resp.data.is_last}`);
  postRaw.value = {
    isLast: resp.data.is_last,
    lastId: resp.data.last_id,
  };
  posts.value = posts.value.concat(resp.data.posts);
  await showLoading.end();
  isReq.value = false;
  showSnackbar.success(`加载了 ${resp.data.posts.length} 条帖子`);
}

function searchPost(): void {
  if (search.value === "") {
    showSnackbar.warn("请输入搜索内容");
    return;
  }
  const numCheck = Number(search.value);
  if (isNaN(numCheck) || numCheck % 1 !== 0) {
    if (showUser.value) showUser.value = false;
    showSearch.value = true;
  } else createPost(search.value);
}

function getSortLabel(value: number): string {
  const order = sortList.value.find((item) => item.value === value);
  return order ? order.text : "";
}

function getRelatedForumId(viewType: 1 | 2): number | undefined {
  const forumId = topicInfo.value?.topic.related_forum_ids?.[String(viewType)];
  return typeof forumId === "number" && Number.isSafeInteger(forumId) && forumId > 0
    ? forumId
    : undefined;
}

async function newPost(viewType: 1 | 2): Promise<void> {
  const topic = topicInfo.value?.topic;
  if (!topic || publishGid.value <= 0) return;
  if (!canWrite.value) {
    showSnackbar.warn("请先登录米游社账号");
    return;
  }
  const forumId = getRelatedForumId(viewType);
  const query: Record<string, string> = {
    from: "topic",
    topic: curTopic.value,
    topicName: topic.name,
  };
  if (forumId !== undefined) query.forum = String(forumId);
  await router.push({
    name: "新建帖子",
    params: { gid: String(publishGid.value), viewType: String(viewType) },
    query,
  });
}

function handleUserClick(user: TGApp.BBS.Post.User, gid: number): void {
  curGid.value = gid;
  curUid.value = user.uid;
  showImage.value = false;
  showUser.value = true;
}

function showCoverPreview(cover: TGApp.BBS.Post.CoverPreview): void {
  const url = getPostImageDisplayUrl(cover.url);
  previewCover.value = { ...cover, url: url?.href ?? cover.url };
  previewFormat.value = getPostImageDisplayFormat(url?.href ?? cover.url);
  showUser.value = false;
  showImage.value = true;
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

@media (prefers-reduced-motion: reduce) {
  .post-topic-top.wide {
    transition: none;
  }
}

.post-topic-top {
  @include github-styles.github-card;

  position: relative;
  display: flex;
  overflow: hidden;
  max-width: 100%;
  height: 48px;
  box-sizing: border-box;
  align-items: center;
  justify-content: flex-start;
  padding-right: 8px;
  border-radius: 4px;
  margin-right: 12px;
  margin-left: 12px;
  gap: 4px;

  &.wide {
    max-width: 600px;
    transition: max-width var(--motion-duration-normal) var(--motion-ease-standard);
  }

  &.thin {
    max-width: 400px;
  }
}

.dark .post-topic-top {
  @include github-styles.github-card("dark");
}

.post-topic-cover {
  position: relative;
  display: grid;
  width: 48px;
  height: 100%;
  flex-shrink: 0;
  background: var(--common-shadow-1);
  place-items: center;

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
}

.post-topic-info {
  position: relative;
  display: flex;
  overflow: hidden;
  max-width: 100%;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
}

.post-topic-title {
  position: relative;
  z-index: 1;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 20px;
}

.post-topic-desc {
  overflow: hidden;
  max-width: 100%;
  font-size: 12px;
  line-height: 16px;
  max-lines: 1;
  text-overflow: ellipsis;
  white-space: nowrap;
  word-break: break-all;
}

.post-topic-pinned-icon {
  transform: rotate(45deg);
}

.post-topic-pinned-trigger {
  position: absolute;
  bottom: 0;
  left: 0;
  display: grid;
  padding: 2px 3px;
  border: 0;
  border-radius: 0 4px;
  background: var(--tgc-btn-1);
  color: var(--btn-text);
  cursor: pointer;
  place-items: center;

  &:hover,
  &:focus-visible {
    background: color-mix(in srgb, var(--tgc-btn-1) 84%, white);

    .post-topic-pinned-icon {
      transform: rotate(45deg) scale(1.1);
    }
  }

  &:focus-visible {
    outline: 2px solid currentcolor;
    outline-offset: -2px;
  }
}

.post-topic-pinned-menu {
  width: 360px;
  max-width: calc(100vw - 32px);
  max-height: 360px;
  overflow-y: auto;
  padding-block: 4px;

  .v-menu > .v-overlay__content > & {
    @include github-styles.github-card-shadow;

    border: 1px solid var(--common-shadow-2);

    html.dark & {
      @include github-styles.github-card-shadow("dark");
    }
  }

  :deep(.v-list-item-title) {
    overflow: hidden;
    font-family: var(--font-title);
    font-size: 14px;
    font-weight: normal;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

.post-topic-id {
  position: absolute;
  z-index: 0;
  top: 0;
  right: 2px;
  color: var(--tgc-od-red);
  font-size: 8px;
}

.post-topic-switch {
  display: flex;
  align-items: flex-end;
  justify-content: center;
  margin-right: 16px;
  gap: 8px;
}

.post-switch-item {
  width: 250px;
}

.post-topic-btn {
  height: 40px;
  background: var(--tgc-btn-1);
  color: var(--btn-text);
  font-family: var(--font-title);
  font-weight: normal;
}

.post-publish-menu {
  padding-block: 4px;

  :deep(.v-list-item--two-line) {
    --v-list-prepend-gap: 16px;

    min-height: 46px;
    padding-block: 5px;
  }

  :deep(.v-list-item-title) {
    font-size: 14px;
    line-height: 20px;
  }

  :deep(.v-list-item-subtitle) {
    font-size: 12px;
    line-height: 16px;
  }

  :deep(.v-list-item__prepend > .v-icon) {
    font-size: 20px;
  }
}

.post-topic-grid {
  display: grid;
  width: 100%;
  font-family: var(--font-title);
  font-weight: normal;
  gap: 12px;
  grid-auto-rows: auto;
  grid-template-columns: repeat(auto-fill, minmax(640px, 1fr));

  &.grid {
    grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
  }

  &.waterfall {
    display: block;
  }
}

.post-topic-conf {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-right: 16px;
  margin-left: auto;
  column-gap: 8px;
}

.post-topic-view-conf.v-btn-toggle {
  height: 36px;
}

.select-item {
  position: relative;
  display: flex;
  align-items: center;
  column-gap: 4px;

  &.main {
    position: relative;
    height: 24px;
    font-family: var(--font-title);
    font-size: 16px;
    font-weight: normal;
  }

  &.sub {
    padding: 8px;
    font-family: var(--font-title);
    font-size: 16px;
    font-weight: normal;

    &:hover {
      background: var(--common-shadow-2);
    }

    &.selected:not(:hover) {
      background: var(--common-shadow-1);
    }
  }

  .icon {
    width: 28px;
    height: 28px;
  }
}
</style>
