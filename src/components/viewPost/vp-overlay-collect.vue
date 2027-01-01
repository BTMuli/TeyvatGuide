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
        <div v-if="props.post?.post.subject" class="topc-meta">
          <v-icon aria-hidden="true" size="16">mdi-file-document-outline</v-icon>
          <span>帖子标题</span>
          <span class="topc-value" :title="props.post.post.subject">
            {{ props.post.post.subject }}
          </span>
        </div>
        <div class="topc-meta">
          <v-icon aria-hidden="true" size="16">mdi-folder-outline</v-icon>
          <span>当前分类</span>
          <span class="topc-value" :title="currentCategories">{{ currentCategories }}</span>
        </div>
      </div>
    </template>
    <div v-if="!collectList.length && !draft" class="topc-empty">暂无自定义分类</div>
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
          :aria-label="item.title"
          :disabled="submit"
          :value="item.title"
          class="topc-check"
          color="var(--tgc-od-blue)"
          density="compact"
          @click.stop
        />
        <div class="topc-item-body">
          <div class="topc-item-title">{{ item.title }}</div>
          <div v-if="item.desc && item.desc !== item.title" class="topc-item-desc">
            {{ item.desc }}
          </div>
        </div>
        <button
          :aria-label="`删除分类 ${item.title}`"
          :disabled="submit || draft !== null"
          class="topc-del-btn"
          title="删除分类"
          type="button"
          @click.stop="deleteCollect(item)"
        >
          <v-icon aria-hidden="true" size="18">mdi-delete-outline</v-icon>
        </button>
      </div>
      <form
        v-if="draft"
        :id="formId"
        ref="draftForm"
        class="topc-draft"
        @submit.prevent="createCollect"
      >
        <div class="topc-draft-title">
          <v-icon aria-hidden="true" size="16">mdi-folder-plus-outline</v-icon>
          新建分类
        </div>
        <v-text-field
          v-model="draft.title"
          :disabled="submit"
          :error-messages="nameError"
          autocomplete="off"
          density="compact"
          hide-details="auto"
          label="分类名称"
          variant="outlined"
          @update:model-value="nameError = ''"
        />
        <v-text-field
          v-model="draft.desc"
          :disabled="submit"
          autocomplete="off"
          density="compact"
          hide-details
          label="分类描述（可选）"
          variant="outlined"
        />
      </form>
    </div>
    <template v-if="!draft" #footerStart>
      <v-btn
        :disabled="submit"
        prepend-icon="mdi-folder-plus-outline"
        size="small"
        variant="tonal"
        @click="startCreate"
      >
        新建分类
      </v-btn>
    </template>
    <template #footer>
      <template v-if="draft">
        <v-btn :disabled="submit" variant="text" @click="draft = null">取消新建</v-btn>
        <v-btn :disabled="submit" :form="formId" :loading="submit" type="submit" variant="flat">
          创建并选中
        </v-btn>
      </template>
      <template v-else>
        <v-btn :disabled="submit" variant="text" @click="visible = false">取消</v-btn>
        <v-btn :disabled="submit" :loading="submit" variant="flat" @click="onSubmit">保存</v-btn>
      </template>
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
import { computed, nextTick, ref, shallowRef, useId, useTemplateRef, watch } from "vue";

type ToPostCollectProps = { post?: TGApp.BBS.Post.FullData };
type ToPostCollectEmits = { submit: [] };

const props = defineProps<ToPostCollectProps>();
const emits = defineEmits<ToPostCollectEmits>();
const visible = defineModel<boolean>();
const titleId = useId();
const formId = useId();
const draftForm = useTemplateRef<HTMLFormElement>("draftForm");
const draft = ref<{ title: string; desc: string } | null>(null);
const nameError = ref<string>("");
const submit = ref<boolean>(false);
const collectList = shallowRef<Array<TGApp.Sqlite.Collection.Collection>>([]);
const postCollect = shallowRef<Array<TGApp.Sqlite.Collection.PcMap>>([]);
const selectList = shallowRef<Array<string>>([]);
const currentCategories = computed<string>(
  () => postCollect.value.map((item) => item.collection).join("、") || "未分类",
);

watch(
  () => visible.value,
  async () => {
    draft.value = null;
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
  postCollect.value = Array.isArray(collectRes) ? collectRes : [];
  selectList.value = postCollect.value.map((i) => i.collection);
}

async function reloadAfterConflict(): Promise<void> {
  // 只保留用户尚未保存的勾选变化，其他分类采用最新状态。同名重建的分类不继承旧选择。
  const saved = new Set(postCollect.value.map((entry) => entry.collectionId));
  const pending = new Map<string, boolean>();
  for (const { id, title } of collectList.value) {
    const checked = selectList.value.includes(title);
    if (checked !== saved.has(id)) pending.set(id, checked);
  }
  await freshData();
  selectList.value = collectList.value
    .filter(({ id, title }) => pending.get(id) ?? selectList.value.includes(title))
    .map(({ title }) => title);
}

async function deleteCollect(item: TGApp.Sqlite.Collection.Collection): Promise<void> {
  if (submit.value || draft.value) return;
  submit.value = true;
  try {
    const ids = await TSUserCollection.getCollectPostIds(item.id);
    const confirmed = await showDialog.check(
      `删除分类“${item.title}”？`,
      `分类中的 ${ids.length} 条收藏会保留，仅属于此分类的帖子将移至未分类。`,
    );
    if (!confirmed) return;
    if (!(await TSUserCollection.deleteCollect(item, ids, "keepPosts"))) {
      showSnackbar.warn("收藏已变化，操作已取消，请核对后重新确认");
      await reloadAfterConflict();
      return;
    }
    collectList.value = collectList.value.filter((entry) => entry.id !== item.id);
    postCollect.value = postCollect.value.filter((entry) => entry.collectionId !== item.id);
    selectList.value = selectList.value.filter((title) => title !== item.title);
    emits("submit");
    showSnackbar.success("分类已删除");
  } catch (e) {
    showSnackbar.error(`删除分类失败：${getErrorMessage(e)}`);
    await TGLogger.Error(`[VpOverlayCollect][deleteCollect] ${e}`);
  } finally {
    submit.value = false;
  }
}

async function startCreate(): Promise<void> {
  if (submit.value || draft.value) return;
  nameError.value = "";
  draft.value = { title: "", desc: "" };
  await nextTick();
  draftForm.value?.scrollIntoView({ block: "nearest" });
  draftForm.value?.querySelector("input")?.focus({ preventScroll: true });
}

function validateCollectTitle(title: string): string {
  if (!title) return "请输入分类名称";
  if (title === "未分类") return "不能使用“未分类”作为分类名称";
  if (collectList.value.some((item) => item.title === title)) return "分类名称已存在";
  return "";
}

async function reportCreateCollectError(created: boolean, error: unknown): Promise<void> {
  const message = created ? "分类已创建，刷新列表失败" : "新建分类失败";
  showSnackbar.error(`${message}：${getErrorMessage(error)}`);
  await TGLogger.Error(`[VpOverlayCollect][createCollect] ${error}`);
}

async function createCollect(): Promise<void> {
  if (submit.value || !draft.value) return;
  const title = draft.value.title.trim();
  nameError.value = validateCollectTitle(title);
  if (nameError.value) {
    draftForm.value?.querySelector("input")?.focus();
    return;
  }

  submit.value = true;
  let created = false;
  try {
    created = await TSUserCollection.createCollect(title, draft.value.desc.trim());
    if (!created) {
      nameError.value = "分类名称已存在";
      return;
    }
    collectList.value = await TSUserCollection.getCollectList();
    selectList.value = [...selectList.value, title];
    showSnackbar.success("已创建并选中分类");
  } catch (e) {
    await reportCreateCollectError(created, e);
  } finally {
    if (created) draft.value = null;
    submit.value = false;
  }
}

async function onSubmit(): Promise<void> {
  if (submit.value || draft.value) return;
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
  gap: 4px;
}

.topc-title {
  margin: 0 0 4px;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.topc-meta {
  display: flex;
  align-items: center;
  color: var(--box-text-4);
  font-size: 12px;
  gap: 4px;
  line-height: 20px;
  white-space: nowrap;
}

.topc-value {
  overflow: hidden;
  margin-left: 8px;
  color: var(--box-text-2);
  font-size: 14px;
  text-overflow: ellipsis;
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

.topc-draft {
  display: flex;
  flex-direction: column;
  padding: 12px;
  border: 1px solid var(--common-focus-ring);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
  gap: 12px;
}

.topc-draft-title {
  display: flex;
  align-items: center;
  font-size: 14px;
  font-weight: 500;
  gap: 8px;
  line-height: 20px;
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
  color: var(--box-text-1);
  font-size: 11px;
  line-height: 14px;
  opacity: 0.64;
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
