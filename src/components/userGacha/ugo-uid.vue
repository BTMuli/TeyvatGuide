<!-- UIGF4导入导出组件 -->
<template>
  <TopOverlay
    v-model="visible"
    :closeAriaLabel="`关闭${title}祈愿记录`"
    :closeDisabled="submitting"
    :showShare="false"
    :titleId
    blurVal="8px"
    panelWidth="560px"
  >
    <template #icon>
      <v-icon size="22">
        {{
          props.mode === "import" ? "mdi-database-import-outline" : "mdi-database-export-outline"
        }}
      </v-icon>
    </template>
    <template #header>
      <div class="ugo-heading">
        <div class="ugo-title-row">
          <h2 :id="titleId" class="ugo-title">{{ title }}祈愿记录</h2>
          <span v-if="data.length > 0" class="ugo-count">
            已选 {{ selectedData.length }} / {{ data.length }}
          </span>
        </div>
        <button
          :disabled="submitting"
          :title="`选择 UIGF JSON 文件路径：${fp}`"
          class="ugo-fp"
          type="button"
          @click="selectFile()"
        >
          <v-icon aria-hidden="true" size="14">mdi-folder-open-outline</v-icon>
          <span class="ugo-fp-path">{{ fp }}</span>
        </button>
      </div>
    </template>
    <div v-if="props.mode === 'import' && importRaw" class="ugo-header">
      <div class="ugo-header-item">
        <span>导出应用</span>
        <span>
          {{ importRaw.data.info.export_app }} {{ importRaw.data.info.export_app_version }}
        </span>
      </div>
      <div class="ugo-header-item">
        <span>UIGF 版本</span>
        <span>
          {{ importRaw.isV4 ? importRaw.data.info.version : importRaw.data.info.uigf_version }}
        </span>
      </div>
      <div class="ugo-header-item">
        <span>导出时间</span>
        <span>{{ fmtUtil.dateTime(Number(importRaw.data.info.export_timestamp) * 1000) }}</span>
      </div>
    </div>
    <div v-if="data.length === 0" class="ugo-empty">
      {{
        props.mode === "import"
          ? "请选择包含祈愿记录的 UIGF JSON 文件"
          : "本地暂无可导出的祈愿或颂愿记录"
      }}
    </div>
    <v-item-group v-else v-model="selectedData" class="ugo-content" multiple>
      <v-item v-for="item in data" :key="`${item.uid}-${item.isUgc}`" :value="item">
        <template #default="{ isSelected, toggle }">
          <div :class="{ 'is-selected': isSelected }" class="ugo-item" @click="toggle">
            <div class="ugo-item-left">
              <div class="ugo-item-title">
                <span>UID {{ maskUidTail(item.uid) }} · {{ item.length }} 条</span>
                <span :class="{ ugc: item.isUgc }" class="ugo-item-tag">
                  {{ item.isUgc ? "颂愿记录" : "祈愿记录" }}
                </span>
              </div>
              <div class="ugo-item-sub">{{ item.time }}</div>
            </div>
            <button
              :aria-checked="isSelected"
              :aria-label="`${maskUidTail(item.uid)} ${item.isUgc ? '颂愿记录' : '祈愿记录'}`"
              :class="{ active: isSelected }"
              :disabled="submitting"
              class="ugo-item-check"
              role="checkbox"
              type="button"
              @click.stop="toggle"
            >
              <v-icon aria-hidden="true" size="22">
                {{
                  isSelected ? "mdi-checkbox-marked-circle" : "mdi-checkbox-blank-circle-outline"
                }}
              </v-icon>
            </button>
          </div>
        </template>
      </v-item>
    </v-item-group>
    <template #footer>
      <v-btn :disabled="submitting" variant="text" @click="visible = false">取消</v-btn>
      <v-btn
        :disabled="selectedData.length === 0"
        :loading="submitting"
        variant="flat"
        @click="handleSelected()"
      >
        {{ title }}
      </v-btn>
    </template>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import TSUserGacha from "@Sqlm/userGacha.js";
import TSUserGachaB from "@Sqlm/userGachaB.js";
import { path } from "@tauri-apps/api";
import { open } from "@tauri-apps/plugin-dialog";
import fmtUtil from "@utils/display/fmtUtil.js";
import { maskUidTail } from "@utils/display/TGUid.js";
import { checkUigfData, exportUigf4Data, readUigf4Data, readUigfData } from "@utils/gacha/UIGF.js";
import TGLogger from "@utils/system/TGLogger.js";
import { computed, onMounted, ref, shallowRef, useId, watch } from "vue";

type UgoUidProps = {
  /** 导入/导出 */
  mode: "import" | "export";
  /** filePathImport，导入路径 */
  fpi?: string;
  /** filePathExport，导出路径 */
  fpe?: string;
};
/**
 * UID项
 */
type UgoUidItem = {
  /** UID */
  uid: string;
  /** 数据条数 */
  length: number;
  /** 数据时间段 */
  time: string;
  /** 是否是颂愿数据 */
  isUgc: boolean;
};
/** 兼容不同版本的导入 */
type UgoUidImportRaw =
  | { isV4: true; data: TGApp.Plugins.UIGF.Schema4 }
  | { isV4: false; data: TGApp.Plugins.UIGF.Schema };

const fpEmptyText = "点击选择文件路径";

const props = defineProps<UgoUidProps>();
const visible = defineModel<boolean>();
const titleId = useId();
const fp = ref<string>(fpEmptyText);
const submitting = ref<boolean>(false);
const importRaw = shallowRef<UgoUidImportRaw>();
const dataRaw = shallowRef<TGApp.Plugins.UIGF.Schema4>();
const data = shallowRef<Array<UgoUidItem>>([]);
const selectedData = shallowRef<Array<UgoUidItem>>([]);
const title = computed<string>(() => (props.mode === "import" ? "导入" : "导出"));

onMounted(async () => {
  if (props.mode === "export") fp.value = await getDefaultSavePath();
});

watch(
  () => [visible.value, props.mode, props.fpi, props.fpe],
  async () => {
    if (visible.value) await refreshData();
  },
);

async function getDefaultSavePath(): Promise<string> {
  const tsNow = Math.floor(Date.now() / 1000);
  return `${await path.downloadDir()}${path.sep()}UIGFv4.2_${tsNow}.json`;
}

async function refreshData(): Promise<void> {
  selectedData.value = [];
  data.value = [];
  dataRaw.value = undefined;
  importRaw.value = undefined;
  if (props.mode === "import") {
    fp.value = props.fpi ?? fpEmptyText;
    await refreshImport();
  } else {
    fp.value = props.fpe ?? (await getDefaultSavePath());
    await refreshExport();
  }
}

async function selectFile(): Promise<void> {
  const defaultPath =
    props.mode === "import" ? await getDefaultSavePath() : await path.downloadDir();
  const file = await open({
    multiple: false,
    title: "选择文件",
    filters: [{ name: "UIGF JSON", extensions: ["json"] }],
    defaultPath,
    directory: false,
  });
  if (file === null) {
    showSnackbar.cancel("已取消文件选择");
    return;
  }
  fp.value = file;
  if (props.mode === "import") await refreshImport();
}

async function refreshImport(): Promise<void> {
  if (fp.value === fpEmptyText) return;
  try {
    await showLoading.start("正在导入数据...", "正在验证数据...");
    const isV4 = await checkUigfData(fp.value);
    if (isV4 === null) {
      await showLoading.end();
      return;
    }
    await showLoading.update("数据验证成功，正在读取数据...");
    if (isV4) {
      const read = await readUigf4Data(fp.value);
      importRaw.value = { isV4: true, data: read };
      const hk4eUids = read.hk4e?.map(parseData4) ?? [];
      const ugcUids = read.hk4e_ugc?.map(parseUgc) ?? [];
      data.value = [...hk4eUids, ...ugcUids];
    } else {
      const read = await readUigfData(fp.value);
      importRaw.value = { isV4: false, data: read };
      data.value = [parseData(read)];
    }
    await showLoading.end();
  } catch (e) {
    await showLoading.end();
    if (e instanceof Error) {
      showSnackbar.error(`[${e.name}] ${e.message}`);
      await TGLogger.Error(`[UgoUid][handleImportData] ${e.name} ${e.message}`);
    } else {
      showSnackbar.error(`[${e}]`);
      await TGLogger.Error(`[UgoUid][handleImportData] ${e}`);
    }
  }
}

function parseData(data: TGApp.Plugins.UIGF.Schema): UgoUidItem {
  const timeList = data.list.map((item) => new Date(item.time).getTime());
  return {
    uid: data.info.uid,
    length: data.list.length,
    time: `${fmtUtil.dateTime(Math.min(...timeList))} ~ ${fmtUtil.dateTime(Math.max(...timeList))}`,
    isUgc: false,
  };
}

function parseData4(data: TGApp.Plugins.UIGF.GachaHk4e): UgoUidItem {
  const timeList = data.list.map((item) => new Date(item.time).getTime());
  return {
    uid: data.uid.toString(),
    length: data.list.length,
    time: `${fmtUtil.dateTime(Math.min(...timeList))} ~ ${fmtUtil.dateTime(Math.max(...timeList))}`,
    isUgc: false,
  };
}

function parseUgc(data: TGApp.Plugins.UIGF.GachaUgc): UgoUidItem {
  const timeList = data.list.map((item) => new Date(item.time).getTime());
  return {
    uid: data.uid.toString(),
    length: data.list.length,
    time: `${fmtUtil.dateTime(Math.min(...timeList))} ~ ${fmtUtil.dateTime(Math.max(...timeList))}`,
    isUgc: true,
  };
}

async function refreshExport(): Promise<void> {
  const uidHk4e = await TSUserGacha.getUidList();
  const uidUgc = await TSUserGachaB.getUidList();
  const tmpData: Array<UgoUidItem> = [];
  for (const uid of uidHk4e) {
    const dataRaw = await TSUserGacha.record.all(uid);
    tmpData.push(parseLocalHk4e(dataRaw));
  }
  for (const uid of uidUgc) {
    const dataRaw = await TSUserGachaB.getGachaRecords(uid);
    tmpData.push(parseLocalUgc(dataRaw));
  }
  data.value = tmpData;
}

function parseLocalHk4e(data: Array<TGApp.Sqlite.Gacha.Gacha>): UgoUidItem {
  const timeList = data.map((item) => new Date(item.time).getTime());
  return {
    uid: data[0].uid,
    length: data.length,
    time: `${fmtUtil.dateTime(Math.min(...timeList))} ~ ${fmtUtil.dateTime(Math.max(...timeList))}`,
    isUgc: false,
  };
}

function parseLocalUgc(data: Array<TGApp.Sqlite.Gacha.GachaB>): UgoUidItem {
  const timeList = data.map((item) => new Date(item.time).getTime());
  return {
    uid: data[0].uid,
    length: data.length,
    time: `${fmtUtil.dateTime(Math.min(...timeList))} ~ ${fmtUtil.dateTime(Math.max(...timeList))}`,
    isUgc: true,
  };
}

async function handleSelected(): Promise<void> {
  if (props.mode === "import") return await handleImport();
  return await handleExport();
}

async function handleImport(): Promise<void> {
  if (!importRaw.value) {
    showSnackbar.error("未获取到数据");
    fp.value = fpEmptyText;
    return;
  }
  if (selectedData.value.length === 0) {
    showSnackbar.warn("请至少选择一项记录");
    return;
  }
  submitting.value = true;
  await showLoading.start("正在导入数据...");
  try {
    if (importRaw.value.isV4) {
      for (const item of selectedData.value) {
        await showLoading.update(`正在导入 UID: ${maskUidTail(item.uid)}`);
        if (!item.isUgc) {
          const dataFind = importRaw.value.data.hk4e?.find((i) => i.uid.toString() === item.uid);
          if (!dataFind) {
            showSnackbar.error(`未找到 UID: ${maskUidTail(item.uid)}`);
            await new Promise<void>((resolve) => setTimeout(resolve, 1000));
            continue;
          }
          await TSUserGacha.mergeUIGF4(dataFind, true);
        } else {
          const dataFind = importRaw.value.data.hk4e_ugc?.find(
            (i) => i.uid.toString() === item.uid,
          );
          if (!dataFind) {
            showSnackbar.error(`未找到 UID: ${maskUidTail(item.uid)}`);
            await new Promise<void>((resolve) => setTimeout(resolve, 1000));
            continue;
          }
          await TSUserGachaB.mergeUIGF4(dataFind, true);
        }
      }
    } else {
      const iUid = selectedData.value[0].uid;
      await showLoading.update(`正在导入 UID: ${maskUidTail(iUid)}`);
      await TSUserGacha.mergeUIGF(iUid, importRaw.value.data.list, true);
    }
    await showLoading.end();
    showSnackbar.success("导入成功，即将刷新页面");
    await new Promise<void>(() => setTimeout(() => window.location.reload(), 1500));
  } finally {
    submitting.value = false;
  }
}

async function handleExport(): Promise<void> {
  if (selectedData.value.length === 0) {
    showSnackbar.warn("请至少选择一项记录");
    return;
  }
  submitting.value = true;
  const totalCnt = selectedData.value.map((s) => s.length).reduce((a, b) => a + b, 0);
  await showLoading.start(
    "正在导出数据...",
    `${selectedData.value.length} 个 UID · ${totalCnt} 条记录`,
  );
  try {
    await exportUigf4Data(
      selectedData.value.filter((i) => !i.isUgc).map((s) => s.uid.toString()),
      selectedData.value.filter((i) => i.isUgc).map((s) => s.uid.toString()),
      fp.value,
    );
    await showLoading.end();
    showSnackbar.success(`导出成功：${fp.value}`);
    fp.value = await getDefaultSavePath();
  } finally {
    submitting.value = false;
  }
}
</script>
<style lang="scss" scoped>
.ugo-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.ugo-title-row {
  display: flex;
  min-width: 0;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}

.ugo-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.ugo-count {
  flex-shrink: 0;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.ugo-fp {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: inline-flex;
  max-width: 100%;
  align-items: center;
  padding: 2px 4px;
  border: none;
  border-radius: 4px;
  margin-left: -4px;
  background: transparent;
  color: var(--box-text-4);
  cursor: pointer;
  font: inherit;
  font-size: 12px;
  gap: 4px;
  line-height: 16px;
  text-align: left;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    color var(--motion-duration-fast) var(--motion-ease-standard);

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  &:disabled {
    cursor: not-allowed;
    opacity: 0.6;
  }

  &:hover:not(:disabled) {
    background: var(--common-shadow-1);
    color: var(--box-text-1);
  }
}

.ugo-fp-path {
  overflow: hidden;
  min-width: 0;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ugo-header {
  display: flex;
  width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  padding: 8px 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-2);
  gap: 4px;
}

.ugo-header-item {
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
  gap: 8px;
  line-height: 20px;

  :first-child {
    flex-shrink: 0;
    color: var(--box-text-4);
  }

  :last-child {
    overflow: hidden;
    color: var(--box-text-1);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

.ugo-empty {
  display: flex;
  min-height: 100px;
  align-items: center;
  justify-content: center;
  padding: 16px;
  border: 1px dashed var(--common-shadow-1);
  border-radius: 8px;
  color: var(--box-text-4);
  font-size: 13px;
}

.ugo-content {
  display: flex;
  width: 100%;
  flex-direction: column;
  gap: 8px;
}

.ugo-item {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
  cursor: pointer;
  gap: 12px;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &:hover {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-2);
  }

  &.is-selected {
    border-color: var(--tgc-od-green);
    background: var(--box-bg-2);
  }
}

.ugo-item-left {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.ugo-item-title {
  display: flex;
  align-items: center;
  column-gap: 8px;
  font-family: var(--font-title);
  font-size: 15px;
  font-weight: normal;
  line-height: 20px;
}

.ugo-item-tag {
  padding: 0 6px;
  border-radius: 4px;
  background: var(--box-bg-3);
  color: var(--tgc-od-blue);
  font-family: var(--font-text);
  font-size: 12px;
  line-height: 18px;

  &.ugc {
    color: var(--tgc-od-orange);
  }
}

.ugo-item-sub {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.ugo-item-check {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: inline-flex;
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: transparent;
  color: var(--box-text-4);
  cursor: pointer;
  transition: color var(--motion-duration-fast) var(--motion-ease-standard);

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }

  &.active {
    color: var(--tgc-od-green);
  }
}
</style>
