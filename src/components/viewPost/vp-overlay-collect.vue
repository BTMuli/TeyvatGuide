<template>
  <TopOverlay
    v-model="visible"
    :closeDisabled="submit"
    :showShare="false"
    :titleId
    closeAriaLabel="关闭编辑帖子收藏分类"
    panelWidth="460px"
  >
    <template #header>
      <div class="topc-heading">
        <h2 :id="titleId" class="topc-title">收藏分类</h2>
        <span v-if="props.post?.post.subject" :title="props.post.post.subject" class="topc-subject">
          {{ props.post.post.subject }}
        </span>
      </div>
    </template>
    <div class="topc-cur-collect">
      当前分类：{{
        postCollect.length > 0 ? postCollect.map((i) => i.collection).join("、") : "未分类"
      }}
    </div>
    <div v-if="collectList.length === 0" class="topc-empty">暂无自定义分类，请先新建分类</div>
    <div v-else class="topc-collect-list">
      <div
        v-for="item in collectList"
        :key="item.id"
        :class="{ 'is-selected': selectList.includes(item.title) }"
        class="topc-item"
        @click="toggleCollect(item.title)"
      >
        <v-checkbox-btn
          v-model="selectList"
          :disabled="submit"
          :value="item.title"
          class="topc-check"
          color="var(--tgc-od-blue)"
          density="compact"
          @click.stop
        />
        <div class="topc-item-body">
          <div class="topc-item-title">{{ item.title }}</div>
          <div v-if="item.desc" class="topc-item-desc">{{ item.desc }}</div>
        </div>
        <button
          :aria-label="`删除分类 ${item.title}`"
          :disabled="submit"
          class="topc-del-btn"
          title="删除分类"
          type="button"
          @click.stop="deleteCollect(item)"
        >
          <v-icon aria-hidden="true" size="18">mdi-delete-outline</v-icon>
        </button>
      </div>
    </div>
    <template #footerStart>
      <v-btn
        :disabled="submit"
        prepend-icon="mdi-folder-plus-outline"
        size="small"
        variant="tonal"
        @click="newCollect"
      >
        新建分类
      </v-btn>
    </template>
    <template #footer>
      <v-btn :disabled="submit" variant="text" @click="visible = false">取消</v-btn>
      <v-btn :loading="submit" variant="flat" @click="onSubmit">确定</v-btn>
    </template>
  </TopOverlay>
</template>
<script setup lang="ts">
import TopOverlay from "@comp/app/top-overlay.vue";
import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import TSUserCollection from "@Sqlm/userCollect.js";
import { getErrorMessage } from "@utils/network/errorMessage.js";
import TGLogger from "@utils/system/TGLogger.js";
import { ref, shallowRef, useId, watch } from "vue";

type ToPostCollectProps = { post?: TGApp.BBS.Post.FullData };
type ToPostCollectEmits = { submit: [] };

const props = defineProps<ToPostCollectProps>();
const emits = defineEmits<ToPostCollectEmits>();
const visible = defineModel<boolean>();
const titleId = useId();
const submit = ref<boolean>(false);
const collectList = shallowRef<Array<TGApp.Sqlite.Collection.Collection>>([]);
const postCollect = shallowRef<Array<TGApp.Sqlite.Collection.PcMap>>([]);
const selectList = shallowRef<Array<string>>([]);

watch(
  () => visible.value,
  async () => {
    if (visible.value) await freshData();
  },
);

function toggleCollect(title: string): void {
  if (submit.value) return;
  if (selectList.value.includes(title)) {
    selectList.value = selectList.value.filter((i) => i !== title);
    return;
  }
  selectList.value = [...selectList.value, title];
}

async function freshData(): Promise<void> {
  collectList.value = await TSUserCollection.getCollectList();
  if (!props.post) return;
  const collectRes = await TSUserCollection.getPostCollect(props.post.post.post_id.toString());
  if (Array.isArray(collectRes)) {
    postCollect.value = collectRes;
    selectList.value = postCollect.value.map((i) => i.collection);
    return;
  }
  if (collectRes) {
    postCollect.value = [];
    selectList.value = [];
  }
}

async function deleteCollect(item: TGApp.Sqlite.Collection.Collection): Promise<void> {
  const delCheck = await showDialog.check("确定删除分类？", "该分类若有帖子，则会变为未分类");
  if (!delCheck) {
    showSnackbar.cancel("取消删除");
    return;
  }
  const resD = await TSUserCollection.deleteCollect(item.title, false);
  if (!resD) {
    showSnackbar.error("删除失败");
    return;
  }
  showSnackbar.success("删除成功");
  await freshData();
}

async function newCollect(): Promise<void> {
  let title, desc;
  const titleC = await showDialog.input("新建分类", "请输入分类名称");
  if (titleC === undefined || titleC === false) {
    showSnackbar.cancel("取消新建分类");
    return;
  }
  if (titleC === "未分类") {
    showSnackbar.warn("分类名不可为未分类");
    return;
  }
  if (collectList.value.find((i) => i.title === titleC)) {
    showSnackbar.warn("分类已存在");
    return;
  }
  title = titleC;
  const descC = await showDialog.input("新建分类", "请输入分类描述");
  if (descC === false) return;
  if (descC === undefined) desc = title;
  else desc = descC;
  const res = await TSUserCollection.createCollect(title, desc);
  if (!res) {
    showSnackbar.error("新建失败");
    return;
  }
  showSnackbar.success("新建成功");
  await freshData();
}

async function onSubmit(): Promise<void> {
  if (!props.post) {
    showSnackbar.warn("未找到帖子信息");
    return;
  }
  submit.value = true;
  try {
    const res = await TSUserCollection.updatePostCollect(
      props.post.post.post_id.toString(),
      selectList.value,
    );
    await freshData();
    if (!res) {
      showSnackbar.error("更新失败");
      return;
    }
    emits("submit");
    showSnackbar.success("更新成功");
  } catch (e) {
    showSnackbar.error(`保存分类失败：${getErrorMessage(e)}`);
    await TGLogger.Error(`[VpOverlayCollect][onSubmit] ${e}`);
  } finally {
    submit.value = false;
  }
}
</script>
<style lang="scss" scoped>
.topc-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.topc-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.topc-subject {
  overflow: hidden;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.topc-cur-collect {
  padding: 8px 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-2);
  color: var(--box-text-2);
  font-size: 13px;
  line-height: 20px;
  word-break: break-all;
}

.topc-empty {
  display: flex;
  min-height: 96px;
  align-items: center;
  justify-content: center;
  padding: 16px;
  border: 1px dashed var(--common-shadow-1);
  border-radius: 8px;
  color: var(--box-text-4);
  font-size: 13px;
}

.topc-collect-list {
  display: flex;
  width: 100%;
  flex-direction: column;
  gap: 8px;
}

.topc-item {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: flex;
  min-width: 0;
  align-items: center;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  cursor: pointer;
  gap: 8px;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-2);
  }

  &.is-selected {
    border-color: var(--tgc-od-blue);
    background: var(--box-bg-2);
  }

  :deep(.v-selection-control) {
    flex: 0 0 auto;
  }
}

.topc-check {
  flex: 0 0 auto;
}

.topc-item-body {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.topc-item-title {
  overflow: hidden;
  color: var(--box-text-1);
  font-size: 14px;
  font-weight: 500;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.topc-item-desc {
  overflow: hidden;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.topc-del-btn {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: inline-flex;
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--box-text-4);
  cursor: pointer;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    color var(--motion-duration-fast) var(--motion-ease-standard);

  &:focus-visible {
    outline: 2px solid var(--tgc-od-red);
    outline-offset: 2px;
  }

  &:disabled {
    cursor: not-allowed;
    opacity: 0.5;
  }

  &:hover:not(:disabled) {
    background: var(--box-bg-3);
    color: var(--tgc-od-red);
  }
}
</style>
