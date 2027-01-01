<template>
  <v-app-bar>
    <div class="pc-top">
      <div class="pc-title">
        <img alt="posts" src="/UI/nav/posts.webp" />
        <span>收藏</span>
      </div>
      <v-select
        v-model="curSelect"
        :clearable="curSelect !== '未分类'"
        :hide-details="true"
        :items="collections"
        class="pc-select"
        density="compact"
        label="合集"
        variant="outlined"
      >
        <template #item="{ props, item }">
          <v-list-item :subtitle="item.desc" :title="item.title" v-bind="props" />
        </template>
      </v-select>
      <v-btn-toggle
        v-model="postGridMode"
        :divided="false"
        :mandatory="true"
        class="pc-view-toggle"
        color="var(--tgc-od-blue)"
        variant="outlined"
      >
        <v-btn :value="true" size="small" title="网格布局">
          <v-icon size="16">mdi-view-grid</v-icon>
        </v-btn>
        <v-btn :value="false" size="small" title="列表布局">
          <v-icon size="20">mdi-view-list</v-icon>
        </v-btn>
      </v-btn-toggle>
    </div>
    <template #extension>
      <div class="pc-extension">
        <div class="pc-btns">
          <v-btn
            :title="sortId ? '按更新时间排序' : '按帖子ID排序'"
            class="pc-btn"
            icon="mdi-sort"
            size="small"
            variant="elevated"
            @click="sortPost(!sortId)"
          />
          <v-btn
            :disabled="selectedMode"
            class="pc-btn"
            icon="mdi-refresh"
            size="small"
            title="获取用户收藏"
            variant="elevated"
            @click="freshUser()"
          />
          <v-btn
            :disabled="selectedMode"
            class="pc-btn"
            icon="mdi-import"
            size="small"
            title="导入其他用户收藏"
            variant="elevated"
            @click="freshOther"
          />
          <v-btn
            :icon="selectedMode ? 'mdi-folder-move' : 'mdi-pencil'"
            class="pc-btn"
            size="small"
            title="编辑收藏"
            variant="elevated"
            @click="toSelect()"
          />
          <v-btn
            :disabled="selectedMode"
            class="pc-btn"
            icon="mdi-plus"
            size="small"
            title="新建分类"
            variant="elevated"
            @click="addCollect"
          />
          <v-btn
            :disabled="selectedMode || curSelect === '未分类'"
            class="pc-btn"
            icon="mdi-information"
            size="small"
            title="编辑分类"
            variant="elevated"
            @click="toEdit()"
          />
          <v-btn
            :title="selectedMode ? '删除帖子分类' : '清空合集'"
            class="pc-btn danger-btn"
            icon="mdi-delete"
            size="small"
            variant="elevated"
            @click="deleteOper(false)"
          />
          <v-btn
            :title="selectedMode ? '删除帖子' : '删除合集'"
            class="pc-btn danger-btn"
            icon="mdi-delete-forever"
            size="small"
            variant="elevated"
            @click="deleteOper(true)"
          />
        </div>
        <v-pagination
          v-model="page"
          :length
          :total-visible="view"
          size="small"
          variant="elevated"
        />
      </div>
    </template>
  </v-app-bar>
  <div :class="{ grid: postGridMode }" class="pc-posts">
    <div v-for="post in curPosts" :key="post.post.post_id">
      <TPostCard
        :list-mode="!postGridMode"
        :post
        :select-mode="selectedMode"
        @selected="handleSelected"
        @user-click="handleUserClick"
      />
    </div>
  </div>
  <ToCollectPost v-model="showCollect" :post="selectedPost" @submit="load" />
  <VpOverlayUser v-model="showUser" :gid="curGid" :uid="curUid" />
</template>
<script lang="ts" setup>
import TPostCard from "@comp/app/t-postcard.vue";
import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import ToCollectPost from "@comp/pageCollect/to-collectPost.vue";
import VpOverlayUser from "@comp/viewPost/vp-overlay-user.vue";
import { useTauriListeners } from "@hooks/useTauriListeners.js";
import postReq from "@req/postReq.js";
import TSUserCollection from "@Sqlm/userCollect.js";
import useAppStore from "@store/app.js";
import useUserStore from "@store/user.js";
import { event } from "@tauri-apps/api";
import { maskUid } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef, watch } from "vue";

const { cookie, briefInfo } = storeToRefs(useUserStore());
const { postGridMode } = storeToRefs(useAppStore());
const track = useTauriListeners();

const curSelect = ref<string>("未分类");
const page = ref<number>(1);
const curUid = ref<string>("");
const curGid = ref<number>(2);
const selectedMode = ref<boolean>(false);
const showUser = ref<boolean>(false);
const showCollect = ref<boolean>(false);
const sortId = ref<boolean>(false);

const selectedPost = shallowRef<Array<string>>([]);
const collections = shallowRef<Array<TGApp.Sqlite.Collection.Collection>>([]);
const selected = shallowRef<Array<TGApp.Sqlite.Collection.PostRaw>>([]);

const length = computed<number>(() => Math.ceil(selected.value.length / 12));
const view = computed<number>(() => (length.value === 1 ? 1 : length.value > 5 ? 5 : length.value));
const curPosts = computed<Array<TGApp.BBS.Post.FullData>>(() =>
  selected.value.slice((page.value - 1) * 12, page.value * 12).map((i) => JSON.parse(i.content)),
);

onMounted(async () => {
  await track(event.listen<void>("refreshCollect", load));
  await load();
});

function handleSelected(v: string): void {
  if (!selectedPost.value.includes(v)) {
    selectedPost.value = [...selectedPost.value, v];
    return;
  }
  selectedPost.value = selectedPost.value.filter((i) => i !== v);
}

function sortPost(value: boolean): void {
  let ori = sortId.value;
  sortId.value = value;
  selected.value = selected.value.sort((a, b) =>
    sortId.value ? Number(b.id) - Number(a.id) : Number(b.updated) - Number(a.updated),
  );
  if (ori === sortId.value) return;
  showSnackbar.success(`已${sortId.value ? "按帖子ID排序" : "按更新时间排序"}`);
}

async function load(): Promise<void> {
  await showLoading.start("正在加载收藏帖子", "获取收藏合集");
  try {
    collections.value = await TSUserCollection.getCollectList();
    const target = collections.value.find((item) => item.title === curSelect.value);
    if (target) {
      selected.value = await TSUserCollection.getCollectPostList(target.id);
    } else {
      selected.value = await TSUserCollection.getUnCollectPostList();
      curSelect.value = "未分类";
    }
    sortPost(sortId.value);
    selectedMode.value = false;
    selectedPost.value = [];
    if (page.value > length.value) page.value = 1;
  } catch (error) {
    showSnackbar.error(`加载收藏列表失败：${TGHttps.getErrMsg(error)}`);
    await TGLogger.Error(`[PostCollect][load] ${error}`);
  } finally {
    await showLoading.end();
  }
}

function toSelect(): void {
  if (showUser.value) showUser.value = false;
  if (selectedMode.value) {
    selectedMode.value = false;
    if (selectedPost.value.length === 0) return;
    showCollect.value = true;
    return;
  }
  selectedPost.value = [];
  selectedMode.value = true;
}

async function addCollect(): Promise<void> {
  let title, desc;
  const titleC = await showDialog.input("新建分类", "分类名称：");
  if (titleC === undefined || titleC === false) return;
  if (titleC === "未分类") {
    showSnackbar.warn("分类名不可为未分类");
    return;
  }
  if (collections.value.find((i) => i.title === titleC)) {
    showSnackbar.warn("分类已存在");
    return;
  }
  title = titleC;
  const descC = await showDialog.input("新建分类", "分类描述：");
  if (descC === false) return;
  if (descC === undefined) desc = title;
  else desc = descC;
  const res = await TSUserCollection.createCollect(title, desc);
  if (res) {
    showSnackbar.success("成功新建分类");
    await load();
    return;
  }
  showSnackbar.error("新建失败");
}

async function toEdit(): Promise<void> {
  const collect = collections.value.find((c) => c.title === curSelect.value);
  if (collect === undefined) {
    showSnackbar.warn("未找到合集信息");
    return;
  }
  let cTc = await showDialog.input("修改分类标题", "分类标题：", collect.title);
  if (cTc === false) {
    showSnackbar.cancel("取消修改分类信息");
    return;
  }
  if (typeof cTc !== "string") cTc = collect.title;
  if (cTc === "未分类") {
    showSnackbar.warn("分类名不可为未分类");
    return;
  }
  if (cTc !== collect.title && collections.value.find((c) => c.title === cTc)) {
    showSnackbar.warn("分类名称重复");
    return;
  }
  let cTd = await showDialog.input("修改分类描述", "分类描述：", collect.desc);
  if (typeof cTd !== "string") cTd = collect.desc;
  const cc = await showDialog.check("确定修改？", `[${cTc}] ${cTd}`);
  if (!cc) {
    showSnackbar.cancel("取消修改分类信息");
    return;
  }
  await showLoading.start("正在修改分类信息");
  const check = await TSUserCollection.updateCollect(collect.title, cTc, cTd);
  await showLoading.end();
  if (!check) {
    showSnackbar.warn("修改分类信息失败");
    return;
  }
  showSnackbar.success("成功修改分类信息！");
  await load();
}

async function deleteOper(force: boolean): Promise<void> {
  try {
    if (selectedMode.value) await deletePost(force);
    else await deleteCollect(force);
  } catch (error) {
    showSnackbar.error(`收藏操作失败：${TGHttps.getErrMsg(error)}`);
    await TGLogger.Error(`[PostCollect][deleteOper] ${error}`);
  }
}

async function deletePost(force: boolean = false): Promise<void> {
  const posts = selectedPost.value;
  if (posts.length === 0) {
    showSnackbar.warn("未选择帖子");
    return;
  }
  const title = force ? "删除帖子" : "移除帖子分类";
  const description = force
    ? `将删除选中的 ${posts.length} 条本地收藏，并从所有分类中移除。`
    : `选中的 ${posts.length} 条帖子将移出所有分类，回到未分类。`;
  if (!(await showDialog.check(`确定${title}？`, description))) {
    showSnackbar.cancel("取消操作");
    return;
  }
  await showLoading.start(`正在${title}`);
  let success = 0;
  try {
    for (const post of posts) {
      await showLoading.update(`正在处理帖子: ${post}`);
      try {
        if (await TSUserCollection.deletePostCollect(post, force)) success++;
      } catch (error) {
        await TGLogger.Error(`[PostCollect][deletePost] ${error}`);
      }
    }
  } finally {
    await showLoading.end();
  }
  if (success === posts.length) showSnackbar.success(`成功${title} ${success} 条`);
  else if (success === 0) showSnackbar.error(`${title}失败`);
  else showSnackbar.warn(`${title}成功 ${success} 条，失败 ${posts.length - success} 条`);
  await load();
}

async function deleteCollect(force: boolean): Promise<void> {
  const collection = curSelect.value;
  if (collection === "未分类" && force) {
    showSnackbar.warn("未分类不可删除");
    return;
  }
  const title = force ? "删除分类" : "清空分类";
  const target =
    collection === "未分类" ? null : collections.value.find((item) => item.title === collection);
  if (target === undefined) {
    showSnackbar.warn("分类已变化，请核对后重新确认");
    await load();
    return;
  }
  const postIds = selected.value.map((post) => post.id);
  const count = postIds.length;
  const description =
    collection === "未分类"
      ? `将删除未分类的 ${count} 条本地收藏。`
      : force
        ? `将删除“${collection}”及其中的 ${count} 条本地收藏。这些帖子也会从其他分类中移除。`
        : `将从“${collection}”移出 ${count} 条帖子。仅属于此分类的帖子会回到未分类。`;
  if (!(await showDialog.check(`确定${title}？`, description))) {
    showSnackbar.cancel("取消操作");
    return;
  }
  const deleted = await TSUserCollection.deleteCollect(target, postIds, force ? "delete" : "clear");
  if (!deleted) {
    showSnackbar.warn("收藏已变化，操作已取消，请核对后重新确认");
    await load();
    return;
  }
  showSnackbar.success(`成功${title}`);
  await load();
}

/**
 * 根据合集筛选帖子。
 * @since Beta v0.14.4
 * @param select - 选中的合集标题
 */
async function freshPost(select: string | null): Promise<void> {
  if (select === null) {
    curSelect.value = "未分类";
    return;
  }
  const target = collections.value.find((item) => item.title === select);
  if (select !== "未分类" && !target) {
    await load();
    return;
  }
  await showLoading.start("正在获取合集帖子", `获取合集 ${select}`);
  try {
    const posts = target
      ? await TSUserCollection.getCollectPostList(target.id)
      : await TSUserCollection.getUnCollectPostList();
    if (curSelect.value !== select) return;
    selected.value = posts;
    page.value = 1;
    showSnackbar.success(`切换合集 ${select}，共 ${posts.length} 条帖子`);
  } catch (error) {
    if (curSelect.value !== select) return;
    selected.value = [];
    showSnackbar.error(`获取合集帖子失败：${TGHttps.getErrMsg(error)}`);
    await TGLogger.Error(`[PostCollect][freshPost] ${error}`);
  } finally {
    await showLoading.end();
  }
}

watch(
  () => curSelect.value,
  async () => await freshPost(curSelect.value),
);

async function freshOther(): Promise<void> {
  const uidInput = await showDialog.input("导入其他用户收藏", "米游社UID：");
  if (typeof uidInput === "string") {
    if (isNaN(Number(uidInput))) {
      showSnackbar.warn("UID 格式错误，请输入数字");
      return;
    }
    await freshUser(uidInput);
    return;
  }
  showSnackbar.cancel("取消导入");
}

async function freshUser(uid?: string): Promise<void> {
  if (!cookie.value) {
    showSnackbar.warn("请先登录");
    return;
  }
  const uidReal = uid || briefInfo.value.uid;
  await showLoading.start(`[${maskUid(uidReal)}]获取用户收藏`);
  let res: TGApp.BBS.Collection.UserPostResp | undefined;
  try {
    res = await postReq.user.favorite(cookie.value, uidReal);
    if (res.retcode !== 0) {
      await showLoading.end();
      if (res.retcode === 1001) showSnackbar.warn("用户收藏已设为私密，无法获取");
      else showSnackbar.error(`[${res.retcode}] ${res.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取用户收藏失败：${errMsg}`);
    await TGLogger.Error(`[PostCollect] 获取用户收藏异常`);
    await TGLogger.Error(`[PostCollect] ${e}`);
    return;
  }
  let posts = res.data.list;
  await mergePosts(posts, uid || briefInfo.value.uid);
  while (!res.data.is_last) {
    await showLoading.update(`[offset]${res.data.next_offset} [is_last]${res.data.is_last}`);
    try {
      res = await postReq.user.favorite(
        cookie.value,
        uid || briefInfo.value.uid,
        res.data.next_offset,
      );
      if (res.retcode !== 0) {
        await showLoading.end();
        showSnackbar.error(`[${res.retcode}] ${res.message}`);
        return;
      }
    } catch (e) {
      const errMsg = TGHttps.getErrMsg(e);
      await showLoading.end();
      showSnackbar.error(`获取用户收藏失败：${errMsg}`);
      await TGLogger.Error(`[PostCollect] 获取用户收藏异常`);
      await TGLogger.Error(`[PostCollect] ${e}`);
      return;
    }
    posts = res.data.list;
    await mergePosts(posts, uid || briefInfo.value.uid);
  }
  await showLoading.end();
  showSnackbar.success("获取用户收藏成功，即将刷新页面");
  await new Promise<void>((resolve) => setTimeout(resolve, 1500));
  window.location.reload();
}

// 合并收藏帖子
async function mergePosts(posts: Array<TGApp.BBS.Post.FullData>, collect: string): Promise<void> {
  const title = `用户收藏-${collect}`;
  for (const post of posts) {
    await showLoading.update(`[POST]${post.post.subject} [collection]${title}`);
    const res = await TSUserCollection.addCollect(post.post.post_id, post, title, true);
    if (!res) await TGLogger.Error(`[PostCollect] mergePosts [${post.post.post_id}]`);
  }
}

function handleUserClick(user: TGApp.BBS.Post.User, gid: number): void {
  if (showCollect.value) showCollect.value = false;
  curGid.value = gid;
  curUid.value = user.uid;
  showUser.value = true;
}
</script>
<style lang="css" scoped>
.pc-top {
  position: relative;
  display: flex;
  margin-left: 12px;
  gap: 8px;
}

.pc-title {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;

  img {
    width: 32px;
    height: 32px;
  }

  span {
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: normal;
  }
}

.pc-select {
  min-width: 150px;
}

.pc-extension {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  justify-content: space-between;
  padding: 0 16px;
  margin-bottom: 4px;
}

.pc-btns {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

.pc-btn {
  height: 40px;
  background: var(--tgc-btn-1);
  color: var(--btn-text);
  font-family: var(--font-title);
  font-weight: normal;
}

.pc-posts {
  display: grid;
  gap: 12px;
  grid-auto-rows: auto;
  grid-template-columns: repeat(auto-fill, minmax(640px, 1fr));

  &.grid {
    grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
  }
}

.pc-view-toggle.v-btn-toggle {
  height: 40px;
}

.danger-btn {
  color: var(--tgc-od-red);
}
</style>
