<!-- 胡桃云祈愿备份选择 -->
<template>
  <TopOverlay
    v-model="visible"
    :showShare="false"
    :titleId
    class="hutao-du"
    closeAriaLabel="关闭胡桃云祈愿记录选择"
    panelWidth="420px"
  >
    <template #icon>
      <img alt="" class="hutao-icon" src="/platforms/other/hutao.webp" />
    </template>
    <template #header>
      <h2 :id="titleId" class="hutao-title">{{ title }}祈愿记录</h2>
    </template>
    <div class="hutao-list">
      <v-progress-circular v-if="loading" color="var(--tgc-od-blue)" indeterminate />
      <span v-else-if="uidList.length === 0">
        {{ mode === "upload" ? "本地暂无祈愿记录" : "胡桃云暂无祈愿备份" }}
      </span>
      <label v-for="item in uidList" :key="item.uid" class="hutao-uid">
        <input
          v-model="selectedUid"
          :value="item.uid"
          type="checkbox"
          @change="handleUidChange(item.uid)"
        />
        <span>UID {{ maskUidTail(item.uid) }}</span>
        <span>{{ item.cnt }} 条</span>
      </label>
    </div>
    <template #footer>
      <v-btn variant="text" @click="visible = false">取消</v-btn>
      <v-btn
        :disabled="
          loading || !selectedUid.length || (mode === 'delete' && selectedUid.length !== 1)
        "
        :class="{ 'danger-btn': mode === 'delete' }"
        variant="flat"
        @click="handleSelected"
      >
        {{ title }}
      </v-btn>
    </template>
  </TopOverlay>
</template>

<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import DesktopGachaReq from "@Hutao/request/desktopGachaReq.js";
import TSUserGacha from "@Sqlm/userGacha.js";
import useHutaoStore from "@store/hutao.js";
import { maskUidTail } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import { computed, ref, shallowRef, useId, watch } from "vue";

/**
 * 胡桃云同步操作。
 * @since Beta v0.14.2
 */
export type UgoHutaoMode = "download" | "upload" | "delete";
type UgoHutaoDuUid = { uid: string; cnt: number };
type UgoHutaoDuEmits = { selected: [uids: Array<string>, mode: UgoHutaoMode] };

const visible = defineModel<boolean>({ required: true });
const emits = defineEmits<UgoHutaoDuEmits>();
const { mode } = defineProps<{ mode: UgoHutaoMode }>();
const titleId = useId();
const account = useHutaoStore();
const title = computed<string>(() => ({ upload: "上传", download: "下载", delete: "删除" })[mode]);
const loading = ref<boolean>(false);
const uidList = shallowRef<Array<UgoHutaoDuUid>>([]);
const selectedUid = ref<Array<string>>([]);

watch([visible, () => mode], async ([open, action], _, onCleanup) => {
  if (!open) return;
  let active = true;
  onCleanup(() => {
    active = false;
  });
  loading.value = true;
  selectedUid.value = [];
  uidList.value = [];
  try {
    const list =
      action === "upload"
        ? await loadLocal()
        : (await loadCloud()).map(({ Uid, ItemCount }) => ({ uid: Uid, cnt: ItemCount }));
    if (active) uidList.value = list;
  } catch (error) {
    if (!active) return;
    visible.value = false;
    showSnackbar.error(`获取祈愿记录失败：${TGHttps.getErrMsg(error)}`, 3000);
  } finally {
    if (active) loading.value = false;
  }
});

async function loadCloud(): Promise<TGApp.Plugins.Hutao.DesktopGacha.EntryRes> {
  if (!account.isLogin) throw new Error("请先登录胡桃云");
  return await DesktopGachaReq.entry();
}

async function loadLocal(): Promise<Array<UgoHutaoDuUid>> {
  const list: Array<UgoHutaoDuUid> = [];
  for (const uid of await TSUserGacha.getUidList()) {
    const records = await TSUserGacha.record.all(uid);
    list.push({ uid, cnt: records.length });
  }
  return list;
}

function handleSelected(): void {
  if (
    loading.value ||
    !selectedUid.value.length ||
    (mode === "delete" && selectedUid.value.length !== 1)
  )
    return;
  emits("selected", selectedUid.value, mode);
  visible.value = false;
}

function handleUidChange(uid: string): void {
  if (mode !== "delete") return;
  selectedUid.value = selectedUid.value.includes(uid) ? [uid] : [];
}
</script>

<style lang="scss" scoped>
@media (prefers-reduced-motion: reduce) {
  .hutao-uid {
    transition: none;
  }
}

.hutao-du {
  :deep(.tolp-icon) {
    width: auto;
    height: auto;
    border-radius: 0;
    background: none;
  }
}

.hutao-icon {
  width: 24px;
  height: 24px;
  border-radius: 4px;
  object-fit: cover;
}

.hutao-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  line-height: 26px;
  white-space: nowrap;
}

.hutao-list {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
}

.hutao-uid {
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  cursor: pointer;
  gap: 12px;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    background: var(--box-bg-2);
  }

  &:has(input:checked) {
    border-color: var(--tgc-od-blue);
  }

  input {
    width: 16px;
    height: 16px;
    cursor: pointer;
  }

  span:last-child {
    margin-left: auto;
  }
}

.danger-btn {
  color: var(--tgc-od-red);
}
</style>
