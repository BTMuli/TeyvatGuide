<!-- 千星奇域祈愿记录页面 TODO：处理活动卡池次数共享 -->
<template>
  <v-app-bar>
    <template #prepend>
      <div class="gb-top-title">
        <img alt="byd" class="gb-top-byd" src="/icon/nation/千星奇域.webp" />
        <span>颂愿记录</span>
        <v-select
          v-model="uidCur"
          :hide-details="true"
          :item-title="uidItemTitle"
          :item-value="uidItemValue"
          :items="uidList"
          density="compact"
          label="游戏UID"
          variant="outlined"
        >
          <template #selection="{ item }">
            <span>{{ maskUidTail(item) }}</span>
          </template>
        </v-select>
        <button
          aria-label="前往祈愿记录"
          class="gb-top-gacha"
          title="祈愿"
          type="button"
          @click="toGacha()"
        >
          <img alt="gacha" src="/UI/nav/userGacha.webp" />
        </button>
      </div>
    </template>
    <template #extension>
      <div class="gb-top-btns">
        <v-btn
          class="gb-top-btn"
          :disabled="isRefreshing"
          prepend-icon="mdi-refresh"
          variant="elevated"
          @click="confirmRefresh(false)"
        >
          增量刷新
        </v-btn>
        <v-btn
          class="gb-top-btn"
          :disabled="isRefreshing"
          prepend-icon="mdi-refresh"
          variant="elevated"
          @click="confirmRefresh(true)"
        >
          全量刷新
        </v-btn>
        <v-btn
          class="gb-top-btn"
          prepend-icon="mdi-import"
          variant="elevated"
          @click="importUigf()"
        >
          导入
        </v-btn>
        <v-btn
          class="gb-top-btn"
          prepend-icon="mdi-export"
          variant="elevated"
          @click="exportUigf()"
        >
          导出
        </v-btn>
        <v-btn
          class="gb-top-btn"
          prepend-icon="mdi-database"
          title="将数据库中非中文数据转换为中文"
          variant="elevated"
          @click="checkData()"
        >
          检测数据
        </v-btn>
        <v-btn
          class="gb-top-btn danger-btn"
          prepend-icon="mdi-delete"
          variant="elevated"
          @click="deleteGacha()"
        >
          删除
        </v-btn>
      </div>
    </template>
  </v-app-bar>
  <div class="gb-container">
    <v-tabs v-model="tab" align-tabs="start" class="gb-tab" density="compact">
      <v-tab value="overview">数据概览</v-tab>
      <v-tab value="table">数据表格</v-tab>
    </v-tabs>
    <v-window v-model="tab" class="gb-window">
      <v-window-item class="gb-window-item" value="overview">
        <GbrOverview v-model="gachaListCur" />
      </v-window-item>
      <v-window-item class="gb-window-item" value="table">
        <GbrTable v-model="gachaListCur" />
      </v-window-item>
    </v-window>
  </div>
  <UgoUid v-model="ovShow" :fpe="ovFpe" :fpi="ovFpi" :mode="ovMode" />
</template>
<script lang="ts" setup>
import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import GbrOverview from "@comp/userGacha/gbr-overview.vue";
import GbrTable from "@comp/userGacha/gbr-table.vue";
import UgoUid from "@comp/userGacha/ugo-uid.vue";
import hk4eReq from "@req/hk4eReq.js";
import takumiReq from "@req/takumiReq.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import TSUserGachaB from "@Sqlm/userGachaB.js";
import useUserStore from "@store/user.js";
import { path } from "@tauri-apps/api";
import { open, save } from "@tauri-apps/plugin-dialog";
import { maskUid, maskUidTail, uidItemTitle, uidItemValue } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { onMounted, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";

import { AppGachaBData } from "@/data/index.js";

const GACHA_REQUEST_MAX_RETRIES = 3;

const router = useRouter();
const { account, cookie } = storeToRefs(useUserStore());

const ovMode = ref<"export" | "import">("import");
const ovShow = ref<boolean>(false);
const ovFpi = ref<string>();
const ovFpe = ref<string>();

const authkey = ref<string>("");
const uidCur = ref<string>();
const tab = ref<string>("overview");
const uidList = shallowRef<Array<string>>([]);
const gachaListCur = shallowRef<Array<TGApp.Sqlite.Gacha.GachaB>>([]);
const isRefreshing = ref<boolean>(false);

onMounted(async () => {
  await TGLogger.Info("[UserGachaB][onMounted] 进入千星奇域页面");
  await showLoading.start("正在加载千星奇域祈愿数据", "正在获取UID列表...");
  await reloadUid();
  await showLoading.end();
});

watch(
  () => uidCur.value,
  async () => await loadGachaBList(),
);
watch(
  () => account.value,
  async () => await reloadUid(),
);

/**
 * 跳转至祈愿页面
 */
async function toGacha(): Promise<void> {
  await router.push({ name: "祈愿记录" });
}

async function loadGachaBList(): Promise<void> {
  if (uidCur.value === undefined || uidCur.value === "") return;
  gachaListCur.value = await TSUserGachaB.getGachaRecords(uidCur.value);
  showSnackbar.success(
    `成功获取 ${maskUid(uidCur.value)} 的 ${gachaListCur.value.length} 条祈愿数据`,
  );
  await TGLogger.Info(
    `[GachaB][loadGachaBList] 成功获取 ${uidCur.value} 的 ${gachaListCur.value.length} 条祈愿数据`,
  );
}

async function reloadUid(uid?: string): Promise<void> {
  uidList.value = await TSUserGachaB.getUidList();
  if (uidList.value.length === 0) uidList.value = [account.value.gameUid];
  if (uidList.value.includes(account.value.gameUid)) {
    if (uid === undefined) uidCur.value = account.value.gameUid;
  } else {
    uidList.value = [account.value.gameUid, ...uidList.value];
    if (uid === undefined) uidCur.value = uidList.value[0];
  }
}

/**
 * 刷新祈愿数据
 * @param {boolean} force 是否强制刷新
 * @return {Promise<void>} void
 */
async function confirmRefresh(force: boolean): Promise<void> {
  if (isRefreshing.value) return;
  isRefreshing.value = true;
  try {
    await executeRefresh(force);
  } finally {
    isRefreshing.value = false;
    await showLoading.end();
  }
}

async function executeRefresh(force: boolean): Promise<void> {
  let rfAccount = account.value;
  let rfCk = cookie.value;
  if (!uidCur.value) {
    if (!rfCk) {
      showSnackbar.warn("请先登录");
      await TGLogger.Warn(`[GachaB][confirmRefresh][${rfAccount.gameUid}] 未登录`);
      return;
    }
  } else {
    const gcFind = await TSUserAccount.game.getAccountByGid(uidCur.value.toString());
    console.log(uidCur.value, gcFind);
    if (!gcFind) {
      const check = await showDialog.check(
        `确定刷新？`,
        `未找到 ${maskUidTail(uidCur.value)} 对应 UID，将刷新 ${maskUidTail(rfAccount.gameUid)} 数据`,
      );
      if (!check) return;
    } else {
      const acFind = await TSUserAccount.account.getAccount(gcFind.uid);
      if (!acFind) {
        const check = await showDialog.check(
          `确定刷新？`,
          `未找到 ${maskUidTail(uidCur.value)} 对应 CK，将刷新 ${maskUidTail(rfAccount.gameUid)} 数据`,
        );
        if (!check) return;
      } else {
        rfAccount = gcFind;
        rfCk = acFind.cookie;
      }
    }
  }
  await TGLogger.Info(`[GachaB][${rfAccount.gameUid}] 开始刷新千星奇域祈愿数据`);
  await showLoading.start(`正在刷新祈愿数据`, `UID:${maskUid(rfAccount.gameUid)},正在获取 authkey`);
  let authkeyRes: TGApp.Game.Gacha.AuthKeyResp | undefined;
  try {
    authkeyRes = await takumiReq.bind.authKey(rfCk!, rfAccount);
    if (authkeyRes.retcode !== 0) {
      await showLoading.update("获取authkey失败");
      showSnackbar.error(`[${authkeyRes.retcode}] ${authkeyRes.message}`);
      await TGLogger.Warn(`[GachaB][${rfAccount.gameUid}] 获取 authkey 失败`);
      await TGLogger.Warn(
        `[GachaB][${rfAccount.gameUid}] ${authkeyRes.retcode} ${authkeyRes.message}`,
      );
      await new Promise<void>((resolve) => setTimeout(resolve, 1000));
      await showLoading.end();
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.update("获取authkey失败");
    showSnackbar.error(`获取authkey失败：${errMsg}`);
    await TGLogger.Error(`[GachaB][${rfAccount.gameUid}] 获取 authkey 异常`);
    await TGLogger.Error(`[GachaB][${rfAccount.gameUid}] ${e}`);
    await new Promise<void>((resolve) => setTimeout(resolve, 1000));
    await showLoading.end();
    return;
  }
  authkey.value = authkeyRes.data.authkey;
  await TGLogger.Info(`[GachaB][${rfAccount.gameUid}] 成功获取 authkey`);
  const results: Array<TGApp.App.Gacha.GachaRefRes> = [];
  results.push(await refreshGachaPoolSafely(rfAccount, "1000", "常驻颂愿", force));
  results.push(await refreshGachaPoolSafely(rfAccount, "2000", "活动颂愿", force));
  // await refreshGachaPool(rfAccount, "20011", "活动颂愿·男", force);
  // await refreshGachaPool(rfAccount, "20012", "活动颂愿·男2", force);
  // await refreshGachaPool(rfAccount, "20021", "活动颂愿·女", force);
  // await refreshGachaPool(rfAccount, "20022", "活动颂愿·女2", force);
  const failedResults = results.filter((result) => !result.success);
  await TGLogger.Info(
    `[UserGachaB][${account.value.gameUid}] 刷新祈愿数据完成，失败 ${failedResults.length} 个卡池`,
  );
  await reloadUid(uidCur.value);
  await loadGachaBList();
  if (failedResults.length === results.length) {
    showSnackbar.error("颂愿数据刷新失败");
  } else if (failedResults.length > 0) {
    showSnackbar.warn(
      `颂愿数据已部分刷新，${failedResults.map((result) => result.label).join("、")}失败`,
    );
  } else {
    showSnackbar.success("颂愿数据刷新完成");
  }
}

async function refreshGachaPoolSafely(
  ac: TGApp.Sqlite.Account.Game,
  gachaType: string,
  gachaName: string,
  force: boolean,
): Promise<TGApp.App.Gacha.GachaRefRes> {
  try {
    return await refreshGachaPool(ac, gachaType, gachaName, force);
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`[${gachaName}] 刷新颂愿数据失败：${errMsg}`);
    await TGLogger.Error(
      `[GachaB][${ac.gameUid}][refreshGachaPool] 刷新${gachaName}数据异常：${errMsg}`,
    );
    await TGLogger.Error(`[GachaB][${ac.gameUid}][refreshGachaPool] ${e}`);
    return { success: false, label: gachaName };
  }
}

/**
 * 刷新指定颂愿池数据
 * @since Beta v0.14.4
 * @param ac - 刷新账号
 * @param gachaType - 祈愿池类型
 * @param gachaName - 祈愿池名称
 * @param force - 是否强制刷新
 * @returns 刷新结果
 */
async function refreshGachaPool(
  ac: TGApp.Sqlite.Account.Game,
  gachaType: string,
  gachaName: string,
  force: boolean,
): Promise<TGApp.App.Gacha.GachaRefRes> {
  let endId = "0";
  let reqId = "0";
  const seenIds = new Set<string>();
  const uigfList: Array<TGApp.Plugins.UIGF.GachaItemB> = [];
  let page = 0;
  await showLoading.start(`正在刷新${gachaName}数据`, "");
  if (!force) {
    endId = (await TSUserGachaB.getGachaCheck(ac.gameUid, gachaType)) ?? "0";
  }
  while (true) {
    page++;
    let gachaRes: TGApp.Game.Gacha.GachaBLogResp | undefined;
    let requestError: unknown;
    for (let retryCount = 0; retryCount <= GACHA_REQUEST_MAX_RETRIES; retryCount++) {
      try {
        const response = await hk4eReq.gachaB(authkey.value, gachaType, reqId);
        if (response.retcode === 0) {
          gachaRes = response;
          break;
        }
        requestError = new Error(`[${response.retcode}] ${response.message}`);
      } catch (e) {
        requestError = e;
      }
      if (retryCount < GACHA_REQUEST_MAX_RETRIES) {
        await showLoading.update(
          `[${gachaName}] 第${page}页请求失败，正在重试（${retryCount + 1}/${GACHA_REQUEST_MAX_RETRIES}）`,
        );
      }
    }
    if (!gachaRes) {
      const errMsg = TGHttps.getErrMsg(requestError);
      showSnackbar.error(`[${gachaType}] 获取祈愿数据失败：${errMsg}`);
      await TGLogger.Error(`[GachaB][${ac.gameUid}][refreshGachaPool] 获取祈愿数据异常：${errMsg}`);
      return { success: false, label: gachaName };
    }
    if (!gachaRes.data || !Array.isArray(gachaRes.data.list)) {
      const errMsg = "响应数据缺少颂愿列表";
      showSnackbar.error(`[${gachaType}] ${errMsg}`);
      await TGLogger.Error(`[GachaB][${ac.gameUid}][refreshGachaPool] ${errMsg}`);
      return { success: false, label: gachaName };
    }
    const gachaList = gachaRes.data.list;
    if (gachaList.length === 0) break;
    if (force) await showLoading.update(`[${gachaName}] 第${page}页，${gachaList.length}条`);
    for (const item of gachaList) {
      const id = item.id.toString();
      if (!/^[1-9]\d*$/.test(id) || seenIds.has(id)) throw new Error("颂愿记录 ID 无效或重复");
      seenIds.add(id);
      const pool = item.op_gacha_type === "1000" ? "1000" : "2000";
      if (
        !item.time ||
        !item.item_id ||
        !item.op_gacha_type ||
        item.uid !== ac.gameUid ||
        pool !== gachaType
      ) {
        throw new Error("颂愿记录缺少必要信息或与当前账号、卡池不符");
      }
      if (!force) {
        await showLoading.update(`[${item.item_type}][${item.time}] ${item.item_name}`);
      }
      const tempItem: TGApp.Plugins.UIGF.GachaItemB = {
        id,
        item_id: item.item_id,
        item_name: item.item_name,
        item_type: item.item_type,
        op_gacha_type: item.op_gacha_type,
        rank_type: item.rank_type,
        schedule_id: item.schedule_id,
        time: item.time,
      };
      uigfList.push(tempItem);
    }
    if (!force && seenIds.has(endId)) break;
    reqId = gachaList[gachaList.length - 1].id.toString();
    if (force) await new Promise<void>((resolve) => setTimeout(resolve, 1000));
  }
  // 仅在整池分页成功后提交，防止下次增量刷新越过失败的页。
  if (uigfList.length > 0) await TSUserGachaB.insertGachaList(ac.gameUid, uigfList);
  return { success: true, label: gachaName };
}

/**
 * @since Beta v0.13.0
 * 删除当前UID的祈愿数据
 * @return {Promise<void>} void
 */
async function deleteGacha(): Promise<void> {
  if (gachaListCur.value.length === 0 || !uidCur.value) {
    showSnackbar.error("暂无祈愿数据");
    return;
  }
  await TGLogger.Info(`[GachaB][${uidCur.value}][deleteGacha] 删除祈愿数据`);
  const delCheck = await showDialog.check(
    "确定删除祈愿数据？",
    `UID：${maskUidTail(uidCur.value)}，共 ${gachaListCur.value.length} 条数据`,
  );
  if (!delCheck) {
    showSnackbar.cancel("已取消祈愿数据删除");
    await TGLogger.Info(`[GachaB][${uidCur.value}][deleteGacha] 已取消祈愿数据删除`);
    return;
  }
  const uidList = await TSUserGachaB.getUidList();
  if (uidList.length <= 1) {
    const forceCheck = await showDialog.check("删除后数据库将为空，确定删除？");
    if (!forceCheck) {
      showSnackbar.cancel("已取消祈愿数据删除");
      return;
    }
  }
  await showLoading.start("正在删除祈愿数据", `UID:${maskUid(uidCur.value)}`);
  const label = `已成功删除 ${maskUid(uidCur.value)} 的颂愿数据，即将刷新页面`;
  await TSUserGachaB.deleteRecords(uidCur.value);
  await TGLogger.Info(
    `[UserGachaB][${uidCur.value}][deleteGacha] 成功删除 ${gachaListCur.value.length} 条祈愿数据`,
  );
  await reloadUid();
  await loadGachaBList();
  await showLoading.end();
  showSnackbar.success(label);
  await new Promise<void>((resolve) => setTimeout(resolve, 1500));
  window.location.reload();
}

async function importUigf(): Promise<void> {
  await TGLogger.Info(`[UserGachaB][importUigf] 导入祈愿数据`);
  const selectedFile = await open({
    multiple: false,
    title: "导入UIGF文件",
    filters: [{ name: "UIGF JSON", extensions: ["json"] }],
    defaultPath: await path.downloadDir(),
    directory: false,
  });
  if (selectedFile === null) {
    showSnackbar.cancel("已取消文件选择");
    return;
  }
  ovFpi.value = selectedFile;
  ovMode.value = "import";
  ovShow.value = true;
}

async function exportUigf(): Promise<void> {
  if (!uidCur.value) {
    showSnackbar.error("未获取到 UID");
    return;
  }
  const tsNow = Math.floor(Date.now() / 1000);
  const file = await save({
    title: "导出祈愿数据",
    filters: [{ name: "UIGF JSON", extensions: ["json"] }],
    defaultPath: `${await path.downloadDir()}${path.sep()}UIGFv4.2_${tsNow}.json`,
  });
  if (!file) {
    showSnackbar.cancel("已取消文件保存");
    return;
  }
  await TGLogger.Info(`[UserGachaB][${uidCur.value}][exportUigf] 导出祈愿数据`);
  ovFpe.value = file;
  ovMode.value = "export";
  ovShow.value = true;
}

async function checkData(): Promise<void> {
  let cnt = 0;
  let fail = 0;
  await showLoading.start(
    "正在检测数据",
    `UID:${maskUid(uidCur.value)}，共${gachaListCur.value.length}条颂愿数据`,
  );
  for (const data of gachaListCur.value) {
    const find = AppGachaBData.find((i) => i.id === data.itemId);
    if (!find) {
      await showLoading.update(`未找到 ${data.itemId} 对应元数据，跳过`);
      fail++;
      continue;
    }
    if (data.name !== find.name) {
      await showLoading.update(`${data.name}->${find.name}`);
      await TSUserGachaB.updateNt(data, find);
      cnt++;
    }
  }
  await showLoading.end();
  if (cnt > 0 || fail > 0) {
    showSnackbar.success(`成功补充遗漏数据${cnt}条，失败${fail}条，即将刷新`);
    await new Promise<void>((resolve) => setTimeout(resolve, 1500));
    window.location.reload();
  } else {
    showSnackbar.success(`成功检测${gachaListCur.value.length}条数据，无需更新`);
  }
}
</script>
<style lang="scss" scoped>
.gb-top-title {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-left: 12px;
  column-gap: 8px;

  img {
    width: 32px;
    height: 32px;

    &:last-child {
      cursor: pointer;
    }
  }

  span {
    color: var(--common-text-title);
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: normal;
  }
}

.gb-top-gacha {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 4px;
  background: transparent;
  cursor: pointer;

  &:focus-visible {
    outline: 2px solid var(--common-focus-ring);
    outline-offset: 2px;
  }
}

.gb-top-byd {
  filter: invert(0.75);
}

.dark .gb-top-byd {
  filter: none;
}

.gb-top-btns {
  display: flex;
  margin-bottom: 4px;
  margin-left: 16px;
  column-gap: 8px;
}

.gb-top-btn {
  background: var(--tgc-btn-1);
  color: var(--btn-text);
}

.gb-container {
  display: flex;
  height: calc(100vh - 144px);
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--app-page-bg);
}

.gb-tab {
  height: 40px;
  color: var(--box-text-4);
  font-family: var(--font-title);
  font-weight: normal;

  img {
    width: 16px;
    height: 16px;
    margin-right: 4px;
  }
}

.gb-window {
  width: 100%;
  height: 100%;
  padding: 8px;
}

.gb-window-item {
  height: 100%;
}

.danger-btn {
  color: var(--tgc-od-red);
}
</style>
