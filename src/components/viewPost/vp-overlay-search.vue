<!-- 搜索悬浮层 -->
<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    :topOffset
    class="tops-overlay"
    closeAriaLabel="关闭帖子搜索结果"
    contentMaxHeight="none"
    panelWidth="min(1080px, calc(100vw - 160px))"
  >
    <template #icon>
      <div class="tops-icon-wrap">
        <img :src="gameInfo.icon" alt="" class="tops-game-icon" />
        <span class="tops-icon-badge">
          <v-icon size="12">mdi-magnify</v-icon>
        </span>
      </div>
    </template>
    <template #header>
      <div class="tops-heading">
        <h2 :id="titleId" class="tops-title">
          <span class="tops-title-label">搜索</span>
          <span class="tops-title-keyword">{{ search }}</span>
        </h2>
        <span class="tops-meta">{{ gameInfo.name }} · 已加载 {{ results.length }} 篇</span>
      </div>
      <div class="tops-toolbar">
        <v-btn-toggle
          v-model="sortType"
          :disabled="load"
          :divided="false"
          :mandatory="true"
          aria-label="排序方式"
          class="tops-toggle"
          color="var(--tgc-od-orange)"
          density="compact"
          variant="outlined"
        >
          <v-btn v-for="item in sortOrderList" :key="item.value" :value="item.value" size="small">
            {{ item.text }}
          </v-btn>
        </v-btn-toggle>
        <v-btn-toggle
          v-model="gridMode"
          :divided="false"
          :mandatory="true"
          aria-label="结果视图模式"
          class="tops-toggle"
          color="var(--tgc-od-blue)"
          density="compact"
          variant="outlined"
        >
          <v-btn :value="true" aria-label="网格布局" size="small" title="网格布局">
            <v-icon size="16">mdi-view-grid</v-icon>
          </v-btn>
          <v-btn :value="false" aria-label="列表布局" size="small" title="列表布局">
            <v-icon size="18">mdi-view-list</v-icon>
          </v-btn>
        </v-btn-toggle>
      </div>
    </template>
    <div ref="listRef" :class="{ grid: gridMode && results.length > 0 }" class="tops-list">
      <div v-if="load && results.length === 0" class="tops-state">
        <v-progress-circular color="var(--tgc-od-blue)" indeterminate size="24" />
        <span>正在搜索帖子…</span>
      </div>
      <div v-else-if="results.length === 0" class="tops-state">未找到匹配的帖子</div>
      <TPostCard
        v-for="post in results"
        :key="post.post.post_id"
        :listMode="!gridMode"
        :post
        class="tops-item"
        @user-click="onUserClick"
      />
    </div>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TPostCard from "@comp/app/t-postcard.vue";
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import bbsEnum from "@enum/bbs.js";
import { useBoxReachBottom } from "@hooks/reachBottom.js";
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef, useId, useTemplateRef, watch } from "vue";

type ToPostSearchProps = { gid: number; keyword?: string; topOffset?: string };
type SortSelect<T extends number = number> = { text: string; value: T };

const genSortItem = (
  sort: TGApp.BBS.Post.SearchSortTypeEnum,
): SortSelect<TGApp.BBS.Post.SearchSortTypeEnum> => ({
  text: bbsEnum.post.searchSortTypeDesc(sort),
  value: sort,
});
const sortOrderList: ReadonlyArray<SortSelect<TGApp.BBS.Post.SearchSortTypeEnum>> = [
  bbsEnum.post.searchSortType.LATEST,
  bbsEnum.post.searchSortType.HOT,
].map(genSortItem);

const { gameList } = storeToRefs(useBBSStore());
const { postGridMode: gridMode } = storeToRefs(useAppStore());

const listEl = useTemplateRef<HTMLElement>("listRef");
const { isReachBottom } = useBoxReachBottom(listEl);

const props = defineProps<ToPostSearchProps>();
const visible = defineModel<boolean>();
const titleId = useId();
const emits = defineEmits<{ userClick: [u: TGApp.BBS.Post.User, g: number] }>();

const search = ref<string>();
const lastId = ref<string>("");
const gameId = ref<string>("2");
const isLast = ref<boolean>(false);
const load = ref<boolean>(false);
const sortType = ref<TGApp.BBS.Post.SearchSortTypeEnum>(bbsEnum.post.searchSortType.HOT);
const results = shallowRef<Array<TGApp.BBS.Post.FullData>>([]);
let searchVersion = 0;
const gameInfo = computed<{ icon: string; name: string }>(() => {
  const gameFind = gameList.value.find((v) => v.id.toString() === gameId.value);
  if (gameFind === undefined) return { icon: "/platforms/mhy/mys.webp", name: "未知分区" };
  return { icon: gameFind.app_icon, name: gameFind.name };
});

onMounted(async () => {
  gameId.value = props.gid.toString();
  if (props.keyword && props.keyword !== "") search.value = props.keyword;
  if (visible.value) await searchPosts();
});

watch(
  () => isReachBottom.value,
  async () => {
    if (!isReachBottom.value) return;
    await searchPosts();
  },
);
watch(
  () => sortType.value,
  async () => {
    results.value = [];
    lastId.value = "";
    isLast.value = false;
    await searchPosts();
  },
);
watch(
  () => visible.value,
  async () => {
    if (visible.value && results.value.length === 0) {
      await searchPosts();
    }
  },
);

watch(
  () => props.keyword,
  async () => {
    if (search.value === "" && props.keyword !== "") {
      search.value = props.keyword;
      return;
    }
    if (search.value !== props.keyword && props.keyword !== "" && props.keyword !== null) {
      search.value = props.keyword;
      results.value = [];
      lastId.value = "";
      isLast.value = false;
      if (visible.value) await searchPosts();
    }
  },
);

watch(
  () => props.gid,
  async () => {
    if (gameId.value !== props.gid.toString()) {
      gameId.value = props.gid.toString();
      results.value = [];
      lastId.value = "";
      isLast.value = false;
    }
  },
);

async function searchPosts(): Promise<void> {
  if (!search.value) return;
  const requestVersion = ++searchVersion;
  load.value = true;
  if (!props.gid) {
    showSnackbar.warn("参数错误");
    load.value = false;
    return;
  }
  if (isLast.value) {
    showSnackbar.warn("没有更多了");
    load.value = false;
    return;
  }
  if (search.value === "") {
    showSnackbar.warn("请输入搜索关键词");
    load.value = false;
    return;
  }
  let res: TGApp.BBS.Post.SearchResp | undefined;
  try {
    res = await postReq.search(gameId.value, search.value, lastId.value, sortType.value);
    if (requestVersion !== searchVersion) return;
    if (res.retcode !== 0) {
      showSnackbar.error(`搜索失败：[${res.retcode}] ${res.message}`);
      await TGLogger.Warn(`[VpOverlaySearch] 搜索失败：[${res.retcode}] ${res.message}`);
      load.value = false;
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    if (requestVersion !== searchVersion) return;
    showSnackbar.error(`搜索失败：${errMsg}`);
    await TGLogger.Error(`[VpOverlaySearch] 搜索异常`);
    await TGLogger.Error(`[VpOverlaySearch] ${e}`);
    load.value = false;
    return;
  }
  if (requestVersion !== searchVersion) return;
  if (lastId.value === "") results.value = res.data.posts;
  else results.value = results.value.concat(res.data.posts);
  lastId.value = res.data.last_id;
  isLast.value = res.data.is_last;
  load.value = false;
  if (!visible.value) visible.value = true;
  showSnackbar.success(`成功加载 ${res.data.posts.length} 条数据`);
}

function onUserClick(user: TGApp.BBS.Post.User, gid: number): void {
  emits("userClick", user, gid);
}
</script>
<style lang="scss" scoped>
.tops-overlay {
  :deep(.tolp-icon) {
    overflow: visible;
    background: none;
  }
}

.tops-icon-wrap {
  position: relative;
  display: flex;
  width: 40px;
  height: 40px;
  align-items: center;
  justify-content: center;
}

.tops-game-icon {
  width: 36px;
  height: 36px;
  border-radius: 8px;
  object-fit: cover;
}

.tops-icon-badge {
  position: absolute;
  right: -2px;
  bottom: -2px;
  display: flex;
  width: 18px;
  height: 18px;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--common-shadow-2);
  border-radius: 50%;
  background: var(--app-page-bg);
  color: var(--tgc-od-blue);
}

.tops-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.tops-title {
  display: flex;
  min-width: 0;
  align-items: center;
  margin: 0;
  font-weight: normal;
  gap: 8px;
  line-height: 24px;
}

.tops-title-label {
  flex-shrink: 0;
  color: var(--box-text-4);
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
}

.tops-title-keyword {
  overflow: hidden;
  padding: 0 8px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  line-height: 22px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tops-meta {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.tops-toolbar {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 8px;
}

.tops-toggle {
  border-radius: 4px;
}

.tops-list {
  position: relative;
  display: flex;
  width: 100%;
  max-height: 520px;
  box-sizing: border-box;
  flex-direction: column;
  padding-right: 4px;
  gap: 12px;
  overflow-y: auto;

  &.grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
  }
}

.tops-state {
  display: flex;
  min-height: 180px;
  align-items: center;
  justify-content: center;
  color: var(--box-text-4);
  font-size: 13px;
  gap: 8px;
}
</style>
