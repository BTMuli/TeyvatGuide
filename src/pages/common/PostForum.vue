<!-- 帖子页面 -->
<template>
  <v-app-bar>
    <template #prepend>
      <div class="posts-top">
        <img alt="posts" src="/UI/nav/posts.webp" />
        <span>帖子</span>
        <v-menu v-if="sectionTopPosts.length > 0" location="bottom start" offset="4">
          <template #activator="{ props: menuProps }">
            <v-btn
              v-bind="menuProps"
              aria-label="分区置顶"
              class="posts-pinned-trigger posts-pinned-trigger--section"
              icon
              size="small"
              title="分区置顶"
              variant="flat"
            >
              <img
                v-if="displayedGame?.icon"
                :src="displayedGame.icon"
                alt=""
                class="posts-pin-icon"
              />
              <v-icon v-else aria-hidden="true" icon="mdi-view-grid-outline" size="20" />
              <v-icon aria-hidden="true" class="posts-pin-badge" icon="mdi-pin" size="14" />
            </v-btn>
          </template>
          <v-list aria-label="分区置顶" class="posts-pinned-menu" density="compact">
            <v-list-item
              v-for="post in sectionTopPosts"
              :key="post.post_id"
              @click="createPost({ postId: post.post_id, title: post.title })"
            >
              <template #title>
                <TpTitle
                  :single-line="true"
                  :text="post.title || '无标题帖子'"
                  :title="post.title || '无标题帖子'"
                />
              </template>
            </v-list-item>
          </v-list>
        </v-menu>
        <v-menu
          v-if="displayedForum?.gid === disGid && topPosts.length > 0"
          location="bottom start"
          offset="4"
        >
          <template #activator="{ props: menuProps }">
            <v-btn
              v-bind="menuProps"
              aria-label="版块置顶"
              class="posts-pinned-trigger posts-pinned-trigger--forum"
              icon
              size="small"
              title="版块置顶"
              variant="flat"
            >
              <img
                v-if="displayedBoard?.icon"
                :src="displayedBoard.icon"
                alt=""
                class="posts-pin-icon"
              />
              <v-icon v-else aria-hidden="true" icon="mdi-forum-outline" size="20" />
              <v-icon aria-hidden="true" class="posts-pin-badge" icon="mdi-pin" size="14" />
            </v-btn>
          </template>
          <v-list aria-label="版块置顶" class="posts-pinned-menu" density="compact">
            <v-list-item v-for="post in topPosts" :key="post.post_id" @click="openTopPost(post)">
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
        <v-btn
          v-if="rankRoute"
          :to="rankRoute"
          aria-label="查看版块榜单"
          class="posts-rank-trigger"
          icon="mdi-trophy-outline"
          size="small"
          title="查看版块榜单"
          variant="flat"
        />
      </div>
    </template>
    <div class="posts-switch">
      <v-select
        :modelValue="curGid"
        :disabled="isReq"
        :items="sortGameList"
        :label="gidLabel"
        class="post-switch-item"
        density="compact"
        hide-details
        item-title="text"
        item-value="gid"
        variant="outlined"
        @update:model-value="changeGame"
      >
        <template #selection="{ item }">
          <div class="select-item main">
            <img
              v-if="item.icon"
              :alt="item.text"
              :src="item.icon"
              :title="item.text"
              class="icon"
            />
            <span>{{ item.text }}</span>
          </div>
        </template>
        <template #item="{ props, item }">
          <div :class="{ selected: item.gid === curGid }" class="select-item sub" v-bind="props">
            <img v-if="item.icon" :alt="item.text" :src="item.icon" class="icon" />
            <span>{{ item.text }}</span>
          </div>
        </template>
      </v-select>
      <v-select
        :modelValue="selectedForum"
        :disabled="isReq"
        :items="curForums"
        :label="forumLabel"
        class="post-switch-item"
        density="compact"
        hide-details
        item-title="text"
        return-object
        variant="outlined"
        @update:model-value="changeForum"
      >
        <template #selection="{ item }">
          <div class="select-item main">
            <v-icon v-if="item.value === discoverForumId" class="icon">mdi-compass-outline</v-icon>
            <img v-else :alt="item.text" :src="item.icon" :title="item.text" class="icon" />
            <span>{{ item.text }}</span>
          </div>
        </template>
        <template #item="{ props, item }">
          <div
            :class="{ selected: item.value === selectedForum?.value }"
            class="select-item sub"
            v-bind="props"
          >
            <v-icon v-if="item.value === discoverForumId" class="icon">mdi-compass-outline</v-icon>
            <img v-else :alt="item.text" :src="item.icon" class="icon" />
            <span>{{ item.text }}</span>
          </div>
        </template>
      </v-select>
      <v-select
        v-if="!isDiscover"
        :modelValue="curSortType"
        :disabled="isReq"
        :items="sortOrderList"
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
            :disabled="!selectedForum"
            class="post-forum-btn"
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
      <v-btn :loading="isReq" class="post-forum-btn" variant="elevated" @click="freshPostData()">
        <v-icon>mdi-refresh</v-icon>
        <span>刷新</span>
      </v-btn>
    </div>
    <template #extension>
      <TGameNav
        :key="disGid"
        :gid="disGid"
        style="margin-left: 8px"
        @home-loaded="updateSectionTopPosts"
      />
      <div class="posts-conf">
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
          class="posts-view-conf"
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
  </v-app-bar>
  <div
    ref="postsGridEl"
    :class="{
      grid: postLayoutMode === postLayout.GRID,
      waterfall: postLayoutMode === postLayout.WATERFALL,
    }"
    class="posts-grid"
  >
    <template v-if="postLayoutMode === postLayout.WATERFALL">
      <VpMasonryFlow
        :estimatedBodyHeight="POST_CARD_ESTIMATED_BODY_HEIGHT"
        :items="postFlowItems"
        :maxColumns="POST_WATERFALL_MAX_COLUMNS"
        :maxCoverHeight="POST_COVER_MAX_HEIGHT"
        @layout="handleMasonryLayout"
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
import apiHubReq from "@req/apiHubReq.js";
import forumRankReq from "@req/forumRankReq.js";
import painterReq from "@req/painterReq.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import useCommunityBrowsingStore from "@store/communityBrowsing.js";
import useUserStore from "@store/user.js";
import { createPost } from "@utils/app/TGWindow.js";
import {
  defaultCommunityGid,
  parseBrowsingId,
  resolveBrowsingOption,
} from "@utils/bbs/browsing.js";
import { getImageRankOptions } from "@utils/bbs/forumRank.js";
import type { MasonryItem } from "@utils/bbs/forumRankMasonry.js";
import { POST_COVER_MAX_HEIGHT, getPostCoverRatio } from "@utils/bbs/postCover.js";
import { getPostImageDisplayFormat, getPostImageDisplayUrl } from "@utils/bbs/postImage.js";
import { postLayout } from "@utils/bbs/postLayout.js";
import { canPublishForumPost } from "@utils/bbs/postPublish.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  onWatcherCleanup,
  ref,
  shallowRef,
  useTemplateRef,
  watch,
} from "vue";
import { useRoute, useRouter } from "vue-router";
import type { RouteLocationRaw } from "vue-router";

type SortSelect<T extends number = number> = { text: string; value: T; icon: string };
type SortSelectForum = Omit<SortSelect<TGApp.BBS.Post.ForumSortTypeEnum>, "icon">;
type SortSelectGame = { gid: number; forum: Array<SortSelect>; text: string; icon?: string };
type PublishType = { value: 1 | 2; title: string; desc: string; icon: string };
type PostRaw = { isLast: boolean; lastId: string };

type PostListResp = TGApp.BBS.Forum.PostForumResp | TGApp.BBS.Forum.DiscoverResp;

const discoverForumId = 0;
// 帖子列表每页固定 20 条
const POST_PAGE_SIZE = 20;
// 视口底部空白超过阈值时最多自动续页次数
const POST_FILL_PAGE_LIMIT = 12;
// 底部空白超过该比例时继续加载
const POST_BLANK_RATIO = 0.2;
// 瀑布流卡片封面之外内容的预估高度，用于首次分列
const POST_CARD_ESTIMATED_BODY_HEIGHT = 210;
// 瀑布流最大列数
const POST_WATERFALL_MAX_COLUMNS = 5;
const initializedDiscoverGids = new Set<number>();

// 简单封装选项生成
const genSortOrderItem = (order: TGApp.BBS.Post.ForumSortTypeEnum): SortSelectForum => ({
  text: bbsEnum.post.forumSortTypeDesc(order),
  value: order,
});
const sortOrderList: ReadonlyArray<SortSelectForum> = [
  bbsEnum.post.forumSortType.LATEST_REPLY,
  bbsEnum.post.forumSortType.LATEST_POST,
  bbsEnum.post.forumSortType.HOT,
].map(genSortOrderItem);

const route = useRoute();
const router = useRouter();
const { recentGid, forumByGid, forumSortType } = storeToRefs(useCommunityBrowsingStore());

const curGid = ref<number>(defaultCommunityGid);
const disGid = ref<number>(0);
const curSortType = ref<TGApp.BBS.Post.ForumSortTypeEnum>(
  resolveBrowsingOption(sortOrderList, (item) => item.value, forumSortType.value)?.value ??
    bbsEnum.post.forumSortType.LATEST_REPLY,
);

const gidLabel = ref<string>("分区");
const forumLabel = ref<string>("版块");
const sortLabel = ref<string>("排序");

const firstLoad = ref<boolean>(false);
const isReq = ref<boolean>(false);
const syncRefresh = ref<boolean>(true);
const hasPendingChange = ref<boolean>(false);
let hasPendingRouteChange = false;
let appliedRoute = "";

const { isReachBottom } = usePageReachBottom();

const search = ref<string>("");
const showSearch = ref<boolean>(false);
const curUid = ref<string>("");
const showUser = ref<boolean>(false);
const showImage = ref<boolean>(false);
const previewCover = shallowRef<TGApp.BBS.Post.CoverPreview>();
const previewFormat = ref<string>("png");
const postsGridEl = useTemplateRef<HTMLElement>("postsGridEl");
const masonryLowestBottom = ref<number | undefined>();

const bbsStore = useBBSStore();
const { gameList, forumList } = storeToRefs(bbsStore);
const { incognito, postLayoutMode } = storeToRefs(useAppStore());
const { cookie, uid } = storeToRefs(useUserStore());

const selectedForum = shallowRef<SortSelect>();
const sortGameList = shallowRef<Array<SortSelectGame>>([]);
const postRaw = shallowRef<PostRaw>({ isLast: false, lastId: "" });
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
type SectionTopPost = TGApp.BBS.Navigator.Official["data"][number];
const topPosts = shallowRef<Array<TGApp.BBS.Forum.TopPost>>([]);
const sectionPins = shallowRef<{ gid: number; posts: Array<SectionTopPost> }>();
const sectionTopPosts = computed<Array<SectionTopPost>>(() => {
  const pins = sectionPins.value;
  return pins?.gid === disGid.value ? pins.posts : [];
});
const displayedForum = shallowRef<{ gid: number; forumId: number }>();
const displayedGame = computed<SortSelectGame | undefined>(() =>
  sortGameList.value.find((game) => game.gid === disGid.value),
);
const displayedBoard = computed<SortSelect | undefined>(() =>
  displayedGame.value?.forum.find((forum) => forum.value === displayedForum.value?.forumId),
);
const rankAvailability = shallowRef<{ gid: number; forumIds: Array<number> }>();
const rankRoute = computed<RouteLocationRaw | undefined>(() => {
  const forum = displayedForum.value;
  const ranks = rankAvailability.value;
  if (!forum || ranks?.gid !== forum.gid || !ranks.forumIds.includes(forum.forumId))
    return undefined;
  return { name: "版块榜单", params: { gid: forum.gid, forum: forum.forumId } };
});
let topPostRequestId = 0;
let gridResizeObserver: ResizeObserver | undefined;
let scrollFrame = 0;
let blankRefreshUsed = false;
const curGame = computed<SortSelectGame | undefined>(() => {
  return sortGameList.value.find((item) => item.gid === curGid.value);
});
const curForums = computed<Array<SortSelect>>(() => {
  if (!curGame.value) return [];
  return [...curGame.value.forum, { text: "发现", value: discoverForumId, icon: "" }];
});
const isDiscover = computed<boolean>(() => selectedForum.value?.value === discoverForumId);
const currentForumInfo = computed<TGApp.BBS.Forum.GameForumItem | undefined>(() => {
  const forumId = selectedForum.value?.value;
  if (forumId === undefined) return undefined;
  return forumList.value
    .find((item) => item.game_id === curGid.value)
    ?.forums.find((item) => item.id === forumId);
});
const publishTypes = computed<Array<PublishType>>(() => {
  const forum = currentForumInfo.value;
  if (!forum || !canPublishForumPost(forum, 2)) return [];
  if (!canPublishForumPost(forum, 1)) {
    return [
      {
        value: 2,
        title: "发布图文",
        desc: forum.view_type === 2 ? "当前版块仅支持发布图片帖" : "当前版块未开放长文发布",
        icon: "mdi-image-plus-outline",
      },
    ];
  }
  return [
    {
      value: 1,
      title: "发布长文",
      desc: "支持文字、图片与富文本组件",
      icon: "mdi-text-box-plus-outline",
    },
    { value: 2, title: "发布图文", desc: "以图片列表展示帖子", icon: "mdi-image-plus-outline" },
  ];
});
const canWrite = computed<boolean>(
  () => !!uid.value && cookie.value?.ltuid_v2 === uid.value && !!cookie.value?.ltoken_v2.trim(),
);
const reqCk = computed<TGApp.App.Account.Cookie | undefined>(() => {
  if (incognito.value) return undefined;
  return cookie.value;
});

onMounted(() => {
  const grid = postsGridEl.value;
  if (!grid) return;
  gridResizeObserver = new ResizeObserver(() => {
    void fillPostListIfNeeded();
  });
  gridResizeObserver.observe(grid);
  window.addEventListener("scroll", handlePostScroll, { passive: true });
});

onBeforeUnmount(() => {
  gridResizeObserver?.disconnect();
  if (scrollFrame) window.cancelAnimationFrame(scrollFrame);
  window.removeEventListener("scroll", handlePostScroll);
});

onMounted(async () => {
  await showLoading.start("正在加载帖子数据");
  await loadForums();
  if (route.name !== "酒馆" || !sortGameList.value.length) {
    await showLoading.end();
    return;
  }
  applyRouteSelection();
  const gameLabel = curGame.value?.text ?? "";
  await TGLogger.Info(
    `[Posts][${gameLabel}][onMounted][${selectedForum.value?.text ?? ""}] 打开帖子列表`,
  );
  await freshPostData();
  firstLoad.value = true;
  await nextTick();
  await fillPostListIfNeeded();
});

watch([() => route.fullPath, isReq, firstLoad], () => {
  if (!firstLoad.value || isReq.value || route.name !== "酒馆" || route.fullPath === appliedRoute)
    return;
  if (applyRouteSelection()) void freshPostData();
});

watch(displayedForum, async (forum) => {
  if (!forum || forum.forumId === discoverForumId || rankAvailability.value?.gid === forum.gid) {
    return;
  }
  const controller = new AbortController();
  onWatcherCleanup(() => controller.abort());
  try {
    const resp = await forumRankReq.imageForums(forum.gid, controller.signal);
    if (controller.signal.aborted) return;
    if (resp.retcode !== 0) {
      await TGLogger.Warn(`[PostForum] 获取图区榜单版块失败：${resp.retcode} ${resp.message}`);
      return;
    }
    rankAvailability.value = {
      gid: forum.gid,
      forumIds: resp.data.list
        .filter((item) => getImageRankOptions(item.typeList).length > 0)
        .map((item) => item.forum_id),
    };
  } catch (e) {
    if (!controller.signal.aborted) {
      await TGLogger.Warn(`[PostForum] 获取图区榜单版块异常：${TGHttps.getErrMsg(e)}`);
    }
  }
});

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
watch(postLayoutMode, async () => {
  await nextTick();
  await fillPostListIfNeeded();
});
watch(
  () => syncRefresh.value,
  async (newVal, oldVal) => {
    if (!syncRefresh.value) {
      gidLabel.value = `分区-${curGame.value?.text ?? ""}`;
      forumLabel.value = `版块-${selectedForum.value?.text ?? ""}`;
      sortLabel.value = `排序-${isDiscover.value ? "推荐" : getSortLabel(curSortType.value)}`;
    }
    if (syncRefresh.value) {
      refreshSelect();
    }
    if (!oldVal && newVal && hasPendingChange.value) {
      await freshPostData();
    }
  },
);
// 初始化
async function loadForums(): Promise<void> {
  await Promise.all([
    bbsStore.refreshForumList(),
    gameList.value.length ? undefined : bbsStore.refreshGameList(),
  ]);
  const list: Array<SortSelectGame> = [];
  for (const gameForum of forumList.value) {
    const gameFind = gameList.value.find((i) => i.id === gameForum.game_id);
    if (!gameFind) continue;
    const gameItem: SortSelectGame = {
      gid: gameForum.game_id,
      icon: gameFind.app_icon,
      forum: [...gameForum.forums]
        .sort((a, b) => a.order - b.order)
        .map((i) => ({ text: i.name, value: i.id, icon: i.icon_pure })),
      text: gameFind.name,
    };
    list.push(gameItem);
  }
  sortGameList.value = list;
}

function applyRouteSelection(): boolean {
  appliedRoute = route.fullPath;
  const gid = parseBrowsingId(route.query.gid) ?? parseBrowsingId(route.params.gid);
  const forumId = parseBrowsingId(route.query.forum) ?? parseBrowsingId(route.params.forum);
  const game = resolveBrowsingOption(
    sortGameList.value,
    (item) => item.gid,
    gid,
    recentGid.value,
    defaultCommunityGid,
  );
  if (!game) return false;
  const previousGid = curGid.value;
  const previousForum = selectedForum.value?.value;
  const hadPendingChange = hasPendingChange.value;
  curGid.value = game.gid;
  selectedForum.value = getPreferredForum(forumId);
  hasPendingRouteChange = false;
  return (
    hadPendingChange || previousGid !== game.gid || previousForum !== selectedForum.value?.value
  );
}

function getPreferredForum(forumId?: number): SortSelect | undefined {
  return resolveBrowsingOption(
    curForums.value,
    (forum) => forum.value,
    forumId,
    forumByGid.value[curGid.value],
  );
}

async function changeGame(gid: number): Promise<void> {
  const game = sortGameList.value.find((item) => item.gid === gid);
  if (!game || !firstLoad.value || isReq.value) return;
  recentGid.value = gid;
  if (curGid.value === gid) return;
  const previousForum = selectedForum.value;
  curGid.value = gid;
  const matchingForum =
    curForums.value.find((forum) => forum.value === previousForum?.value) ??
    curForums.value.find((forum) => forum.text === previousForum?.text);
  selectedForum.value = matchingForum ?? getPreferredForum();
  hasPendingRouteChange = true;
  await applyFilterChange(`已将分区切换到 ${game.text}`);
}

async function changeForum(selection: SortSelect): Promise<void> {
  const forum = curForums.value.find((item) => item.value === selection?.value);
  if (!forum || !firstLoad.value || isReq.value) return;
  recentGid.value = curGid.value;
  forumByGid.value[curGid.value] = forum.value;
  if (selectedForum.value?.value === forum.value) return;
  selectedForum.value = forum;
  hasPendingRouteChange = true;
  await applyFilterChange(`已将版块切换到 ${forum.text}`);
}

async function changeSort(sort: TGApp.BBS.Post.ForumSortTypeEnum): Promise<void> {
  if (!firstLoad.value || isReq.value || !sortOrderList.some((item) => item.value === sort)) return;
  forumSortType.value = sort;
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

function getSortLabel(value: number): string {
  const order = sortOrderList.find((item) => item.value === value);
  return order ? order.text : "";
}

async function newPost(viewType: 1 | 2): Promise<void> {
  if (!selectedForum.value) return;
  if (!canWrite.value) {
    showSnackbar.warn("请先登录米游社账号");
    return;
  }
  await router.push({
    name: "新建帖子",
    params: { gid: String(curGid.value), viewType: String(viewType) },
    query: { forum: String(selectedForum.value.value), from: "forum" },
  });
}

async function getCurrentPosts(loadMore: boolean = false, forum: number): Promise<PostListResp> {
  if (forum === discoverForumId) {
    const gid = curGid.value;
    const resp = await painterReq.discover(
      gid,
      loadMore ? postRaw.value.lastId : "",
      !initializedDiscoverGids.has(gid),
      reqCk.value,
    );
    if (resp.retcode === 0) initializedDiscoverGids.add(gid);
    return resp;
  }
  if (curSortType.value === 3) {
    return await painterReq.forum.hot(
      forum,
      curGid.value,
      loadMore ? postRaw.value.lastId : undefined,
      POST_PAGE_SIZE,
      reqCk.value,
    );
  }
  return await painterReq.forum.recent(
    forum,
    curGid.value,
    curSortType.value,
    loadMore ? postRaw.value.lastId : undefined,
    POST_PAGE_SIZE,
    reqCk.value,
  );
}

function refreshSelect(): void {
  disGid.value = curGid.value;
  gidLabel.value = "分区";
  forumLabel.value = "版块";
  sortLabel.value = "排序";
}

function updateSectionTopPosts(gid: number, data: TGApp.BBS.Navigator.HomeData): void {
  if (gid !== disGid.value) return;
  sectionPins.value = { gid, posts: data.official?.data?.filter((post) => post.is_top) ?? [] };
}

async function loadTopPosts(forumId: number, gid: number): Promise<void> {
  const requestId = ++topPostRequestId;
  topPosts.value = [];
  if (forumId === discoverForumId) return;
  try {
    const resp = await apiHubReq.forumMain(forumId, gid);
    if (requestId !== topPostRequestId) return;
    if (resp.retcode !== 0) {
      topPosts.value = [];
      await TGLogger.Warn(`[PostForum][loadTopPosts] 获取置顶帖子异常`);
      await TGLogger.Warn(`[PostForum][loadTopPosts] ${resp.retcode}-${resp.message}`);
      return;
    }
    topPosts.value = resp.data.top_posts ?? [];
  } catch (e) {
    if (requestId !== topPostRequestId) return;
    topPosts.value = [];
    await TGLogger.Error(`[PostForum][loadTopPosts] 获取置顶帖子异常`);
    await TGLogger.Error(`[PostForum][loadTopPosts] ${e}`);
  }
}

// 当前视口底部空白不超过阈值时视为已铺满
function isPostListFilled(): boolean {
  const grid = postsGridEl.value;
  if (!grid) return true;
  const scrollTop = window.scrollY || document.documentElement.scrollTop;
  const viewportBottom = scrollTop + window.innerHeight;
  const gridTop = grid.getBoundingClientRect().top + scrollTop;
  const blankLimit = window.innerHeight * POST_BLANK_RATIO;
  if (postLayoutMode.value === postLayout.WATERFALL) {
    const lowest = masonryLowestBottom.value;
    if (lowest !== undefined) return viewportBottom - (gridTop + lowest) <= blankLimit;
  }
  const gridBottom = grid.getBoundingClientRect().bottom + scrollTop;
  return viewportBottom - gridBottom <= blankLimit;
}

function handlePostScroll(): void {
  if (scrollFrame) return;
  scrollFrame = window.requestAnimationFrame(() => {
    scrollFrame = 0;
    void fillPostListIfNeeded();
  });
}

function handleMasonryLayout(lowestBottom: number | undefined): void {
  masonryLowestBottom.value = lowestBottom;
  void fillPostListIfNeeded();
}

async function fillPostListIfNeeded(): Promise<void> {
  if (isReq.value || posts.value.length === 0) return;
  if (isPostListFilled()) return;
  if (postRaw.value.isLast) {
    const scrollTop = window.scrollY || document.documentElement.scrollTop;
    const gridBottom = postsGridEl.value?.getBoundingClientRect().bottom;
    // 仅首屏整体确实未铺满时重试，避免最短列或滚动后的末页触发刷新
    if (
      scrollTop > 0 ||
      blankRefreshUsed ||
      gridBottom === undefined ||
      gridBottom >= window.innerHeight * (1 - POST_BLANK_RATIO)
    )
      return;
    blankRefreshUsed = true;
    await freshPostData(true);
    return;
  }
  isReq.value = true;
  try {
    await fillPostList();
  } finally {
    isReq.value = false;
  }
}

// 单页帖子不足时自动续页，直到当前视口底部空白低于阈值或没有更多数据
async function fillPostList(maxPages: number = POST_FILL_PAGE_LIMIT): Promise<void> {
  const forum = selectedForum.value?.value;
  if (forum === undefined || posts.value.length === 0) return;
  for (let page = 0; page < maxPages; page++) {
    await nextTick();
    if (postRaw.value.isLast || isPostListFilled()) return;
    try {
      const resp = await getCurrentPosts(true, forum);
      if (resp.retcode !== 0) {
        await TGLogger.Warn(`[PostForum][fillPostList] ${resp.retcode}-${resp.message}`);
        return;
      }
      if (resp.data.list.length === 0) return;
      posts.value = posts.value.concat(resp.data.list);
      postRaw.value = {
        isLast: resp.data.is_last ?? !resp.data.last_id,
        lastId: resp.data.last_id,
      };
    } catch (e) {
      const errMsg = TGHttps.getErrMsg(e);
      await TGLogger.Warn(`[PostForum][fillPostList] 自动续页异常：${errMsg}`);
      return;
    }
  }
}

async function freshPostData(retryBlank: boolean = false): Promise<void> {
  if (!selectedForum.value || isReq.value) return;
  if (!retryBlank) blankRefreshUsed = false;
  isReq.value = true;
  hasPendingChange.value = false;
  refreshSelect();
  if (hasPendingRouteChange) {
    hasPendingRouteChange = false;
    const target = router.resolve({
      name: "酒馆",
      params: { gid: curGid.value, forum: selectedForum.value.value },
      query: { ...route.query, gid: undefined, forum: undefined },
    });
    await router.replace(target);
    if (route.fullPath === target.fullPath) appliedRoute = target.fullPath;
  }
  if (showSearch.value) showSearch.value = false;
  if (showUser.value) showUser.value = false;
  if (showImage.value) showImage.value = false;
  const gameLabel = curGame.value?.text ?? "";
  await showLoading.start(`正在刷新${gameLabel}帖子`);
  const forumLabel = selectedForum.value.text;
  const sortLabel = isDiscover.value ? "推荐" : getSortLabel(curSortType.value);
  await TGLogger.Info(
    `[Posts][${gameLabel}][freshPostData][${forumLabel}][${sortLabel}] 刷新帖子列表`,
  );
  await showLoading.update(`版块：${forumLabel}，排序：${sortLabel}`);
  document.documentElement.scrollTo({
    top: 0,
    behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
  });
  // 获取置顶帖子与帖子列表
  displayedForum.value = {
    gid: curGid.value,
    forumId: selectedForum.value.value,
  };
  const topPostTask = loadTopPosts(selectedForum.value.value, curGid.value);
  let postsResp: PostListResp | undefined;
  try {
    postsResp = await getCurrentPosts(false, selectedForum.value.value);
    if (postsResp.retcode !== 0) {
      showSnackbar.error(`[${postsResp.retcode}] ${postsResp.message}`);
      await TGLogger.Warn(`[PostForum][freshPostData] 获取帖子列表异常`);
      await TGLogger.Warn(`[PostForum][freshPostData] ${postsResp.retcode}-${postsResp.message}`);
      await showLoading.end();
      isReq.value = false;
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取帖子列表异常：${errMsg}`);
    await TGLogger.Error(`[PostForum][freshPostData] 获取帖子列表异常`);
    await TGLogger.Error(`[PostForum][freshPostData] ${e}`);
    await showLoading.end();
    isReq.value = false;
  }
  await topPostTask;
  if (!postsResp) return;
  // 处理帖子列表数据
  posts.value = postsResp.data.list;
  postRaw.value = {
    isLast: postsResp.data.is_last ?? !postsResp.data.last_id,
    lastId: postsResp.data.last_id,
  };
  await fillPostList();
  showSnackbar.success(`刷新成功，共加载 ${posts.value.length} 条帖子`);
  await showLoading.end();
  isReq.value = false;
}

async function loadMore(): Promise<void> {
  if (!selectedForum.value) {
    showSnackbar.warn("请先选择一个版块");
    return;
  }
  if (postRaw.value.isLast) {
    showSnackbar.warn("没有更多帖子了");
    return;
  }
  if (isReq.value) return;
  isReq.value = true;
  await showLoading.start("正在加载更多帖子数据", `游戏：${curGame.value?.text}`);

  // 获取帖子列表
  let postsResp: PostListResp | undefined;
  try {
    postsResp = await getCurrentPosts(true, selectedForum.value.value);
    if (postsResp.retcode !== 0) {
      showSnackbar.error(`[${postsResp.retcode}] ${postsResp.message}`);
      await TGLogger.Warn(`[PostForum][loadMore] 获取帖子列表异常`);
      await TGLogger.Warn(`[PostForum][loadMore] ${postsResp.retcode}-${postsResp.message}`);
      await showLoading.end();
      isReq.value = false;
      return;
    }
    await showLoading.update(
      `版块：${selectedForum.value.text}，排序：${isDiscover.value ? "推荐" : getSortLabel(curSortType.value)}，数量：${postsResp.data.list.length}`,
    );
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取帖子列表异常：${errMsg}`);
    await TGLogger.Error(`[PostForum][loadMore] 获取帖子列表异常`);
    await TGLogger.Error(`[PostForum][loadMore] ${e}`);
    await showLoading.end();
    isReq.value = false;
  }
  if (!postsResp) return;
  // 处理帖子列表数据
  posts.value = posts.value.concat(postsResp.data.list);
  postRaw.value = {
    isLast: postsResp.data.is_last ?? !postsResp.data.last_id,
    lastId: postsResp.data.last_id,
  };
  await nextTick();
  if (!postRaw.value.isLast && !isPostListFilled()) await fillPostList();
  showSnackbar.success(`加载成功，当前共 ${posts.value.length} 条帖子`);
  await showLoading.end();
  isReq.value = false;
}

async function searchPost(): Promise<void> {
  const searchText = typeof search.value === "string" ? search.value.trim() : "";
  if (searchText === "") {
    showSnackbar.warn("请输入搜索内容");
    return;
  }
  const postId = Number(searchText);
  if (Number.isSafeInteger(postId) && postId > 0) {
    await createPost(searchText);
    return;
  }
  if (showUser.value) showUser.value = false;
  showSearch.value = true;
}

async function openTopPost(post: TGApp.BBS.Forum.TopPost): Promise<void> {
  await createPost({ postId: post.post_id, title: post.subject });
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

.posts-top {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-left: 12px;
  gap: 8px;

  > img {
    width: 32px;
    height: 32px;
  }

  > span {
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: normal;
  }
}

.posts-pinned-trigger,
.posts-rank-trigger {
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  border-radius: 8px;
  background: var(--tgc-btn-1);
  color: var(--btn-text);
}

.posts-pin-icon {
  width: 22px;
  height: 22px;
  border-radius: 5px;
  object-fit: contain;
}

.posts-pin-badge {
  position: absolute;
  right: 1px;
  bottom: 1px;
  border-radius: 4px;
  background: var(--tgc-btn-1);
}

.posts-pinned-trigger--section .posts-pin-badge {
  color: var(--tgc-yellow-1);
  transform: rotate(-15deg);
}

.posts-pinned-trigger--forum .posts-pin-badge {
  color: var(--tgc-od-blue);
  transform: rotate(35deg);
}

.posts-pinned-menu {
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

.posts-switch {
  display: flex;
  align-items: flex-end;
  justify-content: center;
  margin-right: 16px;
  gap: 8px;
}

.post-switch-item {
  width: 250px;
}

.post-forum-btn {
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

.posts-conf {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  margin-right: 16px;
  margin-left: auto;
  column-gap: 8px;
}

.posts-view-conf.v-btn-toggle {
  height: 36px;
}

.posts-grid {
  position: relative;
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
    border-radius: 4px;
  }
}
</style>
