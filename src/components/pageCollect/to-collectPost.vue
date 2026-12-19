<template>
  <TopOverlay
    v-model="visible"
    :closeDisabled="submit"
    :showShare="false"
    :titleId
    closeAriaLabel="关闭选择收藏分类"
    panelWidth="440px"
  >
    <template #header>
      <h2 :id="titleId" class="tocp-title">选择分类</h2>
    </template>
    <div v-if="collectList.length === 0" class="tocp-empty">暂无自定义分类，请先新建分类</div>
    <div v-else class="tocp-list">
      <div
        v-for="item in collectList"
        :key="item.id"
        :class="{ 'is-selected': select === item.title }"
        class="tocp-item"
        @click="toggleSelect(item.title)"
      >
        <v-checkbox-btn
          :disabled="submit"
          :model-value="select === item.title"
          class="tocp-check"
          color="var(--tgc-od-blue)"
          density="compact"
          @click.stop
          @update:model-value="select = $event ? item.title : undefined"
        />
        <div class="tocp-item-body">
          <div class="tocp-item-title">{{ item.title }}</div>
          <div v-if="item.desc" class="tocp-item-desc">{{ item.desc }}</div>
        </div>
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
      <v-btn :disabled="!select" :loading="submit" variant="flat" @click="onSubmit">确定</v-btn>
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

type ToPostCollectProps = { post: Array<string> };
type ToPostCollectEmits = { submit: [] };

const props = defineProps<ToPostCollectProps>();
const emits = defineEmits<ToPostCollectEmits>();
const visible = defineModel<boolean>();
const titleId = useId();
const select = ref<string>();
const submit = ref<boolean>(false);
const collectList = shallowRef<Array<TGApp.Sqlite.Collection.Collection>>([]);

watch(
  () => visible.value,
  async () => {
    if (visible.value) await freshData();
  },
);

function toggleSelect(title: string): void {
  if (submit.value) return;
  select.value = select.value === title ? undefined : title;
}

async function onSubmit(): Promise<void> {
  if (!select.value) {
    showSnackbar.warn("请选择分类");
    return;
  }
  submit.value = true;
  try {
    let force = false;
    const forceCheck = await showDialog.check("是否保留原分类", "若否则仅保留新分类");
    if (forceCheck === false) force = true;
    const check = await TSUserCollection.updatePostsCollect(props.post, select.value, force);
    if (!check) {
      showSnackbar.error("保存分类失败");
      return;
    }
    showSnackbar.success(`成功处理 ${props.post.length} 个帖子`);
    emits("submit");
  } catch (e) {
    showSnackbar.error(`保存分类失败：${getErrorMessage(e)}`);
    await TGLogger.Error(`[ToCollectPost][onSubmit] ${e}`);
  } finally {
    submit.value = false;
  }
}

async function newCollect(): Promise<void> {
  let title, desc;
  const titleC = await showDialog.input("新建分类", "请输入分类名称");
  if (titleC === undefined || titleC === false) return;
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
    showSnackbar.warn("新建失败");
    return;
  }
  showSnackbar.success("新建成功");
  await freshData();
}

async function freshData(): Promise<void> {
  collectList.value = await TSUserCollection.getCollectList();
  select.value = undefined;
}
</script>
<style lang="scss" scoped>
.tocp-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.tocp-empty {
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

.tocp-list {
  display: flex;
  width: 100%;
  flex-direction: column;
  gap: 8px;
}

.tocp-item {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: flex;
  min-width: 0;
  align-items: center;
  padding: 8px 12px 8px 8px;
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

.tocp-check {
  flex: 0 0 auto;
}

.tocp-item-body {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.tocp-item-title {
  overflow: hidden;
  color: var(--box-text-1);
  font-size: 14px;
  font-weight: 500;
  line-height: 20px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tocp-item-desc {
  overflow: hidden;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
