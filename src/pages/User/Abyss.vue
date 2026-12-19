<!-- 深境螺旋 -->
<template>
  <v-app-bar>
    <template #prepend>
      <div class="uat-left">
        <div class="uat-title">
          <img alt="icon" src="/UI/nav/userAbyss.webp" />
          <span>深境螺旋</span>
        </div>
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
        <v-btn class="ua-btn" variant="elevated" @click="toCombat()">
          <img alt="combat" src="/UI/nav/userCombat.webp" />
          <span>真境剧诗</span>
        </v-btn>
        <v-btn class="ua-btn" variant="elevated" @click="toChallenge()">
          <img alt="challenge" src="/UI/nav/userChallenge.webp" />
          <span>幽境危战</span>
        </v-btn>
      </div>
    </template>
    <template #append>
      <div class="uat-acts">
        <v-btn
          :disabled="localAbyss.length === 0"
          class="ua-btn"
          prepend-icon="mdi-share"
          variant="elevated"
          @click="shareAbyss()"
        >
          分享
        </v-btn>
        <v-btn class="ua-btn" prepend-icon="mdi-refresh" variant="elevated" @click="refreshAbyss()">
          刷新
        </v-btn>
        <v-btn
          class="ua-btn danger-btn"
          prepend-icon="mdi-delete"
          variant="elevated"
          @click="deleteAbyss()"
        >
          删除
        </v-btn>
      </div>
    </template>
    <template #extension>
      <div class="uat-extension">
        <v-btn class="ua-btn" variant="elevated" @click="showStat = true">
          <img alt="wiki" src="/platforms/other/hutao.webp" />
          <span>统计数据</span>
        </v-btn>
        <div class="uat-extension-right">
          <div class="uat-hutao-account">
            <template v-if="isLoginHutao">
              <img alt="胡桃云" src="/platforms/other/hutao.webp" />
              <span>{{ userName }}</span>
            </template>
            <THutaoLogin v-else />
          </div>
          <v-btn class="ua-btn" prepend-icon="mdi-upload" variant="elevated" @click="uploadAbyss()">
            上传
          </v-btn>
        </div>
      </div>
    </template>
  </v-app-bar>
  <div class="ua-box">
    <v-tabs
      v-if="localAbyss.length > 0"
      v-model="userTab"
      center-active
      class="ua-tabs-box"
      direction="vertical"
    >
      <v-tab
        v-for="item in localAbyss"
        :key="item.id"
        :aria-label="`No.${item.id}，最深抵达${getMaxFloor(item)}，获得渊星${item.totalStar}`"
        :value="item.id"
      >
        <span class="ua-tab">
          <span
            :title="`最深抵达 · ${getMaxFloor(item)} · 获得渊星 · ${item.totalStar}`"
            class="ua-tab-head"
          >
            <span class="ua-tab-name">No.{{ item.id }}</span>
            <span class="ua-tab-floor">{{ getMaxFloor(item) }}</span>
            <span class="ua-tab-record">
              <img alt="获得渊星" src="/icon/star/Abyss.webp" />
              <span>{{ item.totalStar }}</span>
            </span>
          </span>
          <span class="ua-tab-time">
            {{ item.startTime.slice(0, 10) }} ~ {{ item.endTime.slice(0, 10) }}
          </span>
        </span>
      </v-tab>
    </v-tabs>
    <v-window v-model="userTab" class="ua-window" direction="vertical">
      <v-window-item
        v-for="item in localAbyss"
        :key="item.id"
        :value="item.id"
        class="ua-window-item"
      >
        <div :id="`user-abyss-${item.id}`" class="uaw-i-ref">
          <div class="uaw-top">
            <div class="uaw-title">
              <span>第</span>
              <span>{{ item.id }}</span>
              <span>期 UID</span>
              <span>{{ maskUid(uidCur) }}</span>
              <span>更新于</span>
              <span>{{ item.updated }}</span>
            </div>
            <div class="uaw-share">深境螺旋 | Render by TeyvatGuide v{{ version }}</div>
          </div>
          <TSubLine class="uaw-period">统计周期 {{ item.startTime }} ~ {{ item.endTime }}</TSubLine>
          <div :id="`user-abyss-${item.id}-overview`" class="uaw-o-box">
            <TuaOverview :val-text="item.totalBattleTimes" title="战斗次数" />
            <TuaOverview :val-text="item.totalStar" title="获得渊星" />
            <TuaOverview :val-text="getMaxFloor(item)" title="最深抵达" />
            <TuaOverview :val-icons="item.defeatRank" title="最多击破" />
            <TuaOverview :val-icons="item.takeDamageRank" title="最多承伤" />
            <TuaOverview :val-icons="item.damageRank" title="最强一击" />
            <TuaOverview :val-icons="item.normalSkillRank" title="元素战技" />
            <TuaOverview :multi4="true" :val-icons="item.revealRank" title="出战次数" />
            <TuaOverview :val-icons="item.energySkillRank" title="元素爆发" />
          </div>
          <div class="uaw-d-box">
            <div
              v-for="floor in item.floors"
              :id="`user-abyss-${item.id}-floor-${floor.id}`"
              :key="floor.id"
            >
              <TuaDetail :id="item.id" :floor :uid="uidCur" />
            </div>
          </div>
        </div>
      </v-window-item>
      <div v-show="localAbyss.length === 0" class="ua-empty">
        <img alt="empty" src="/UI/app/empty.webp" />
        <span>暂无数据，请尝试刷新</span>
      </div>
    </v-window>
  </div>
  <TFloatingToc :items="tocItems" label="深境螺旋目录" />
  <TuaOvStat v-model="showStat" />
</template>
<script lang="ts" setup>
import TFloatingToc, { type FloatingTocItem } from "@comp/app/t-floating-toc.vue";
import THutaoLogin from "@comp/app/t-hutao-login.vue";
import TSubLine from "@comp/app/t-subline.vue";
import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import TuaDetail from "@comp/userAbyss/tua-detail.vue";
import TuaOvStat from "@comp/userAbyss/tua-ov-stat.vue";
import TuaOverview from "@comp/userAbyss/tua-overview.vue";
import Hutao from "@Hutao/index.js";
import recordReq from "@req/recordReq.js";
import TSUserAbyss from "@Sqlm/userAbyss.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import TSUserAvatar from "@Sqlm/userAvatar.js";
import useHutaoStore from "@store/hutao.js";
import useUserStore from "@store/user.js";
import { getVersion } from "@tauri-apps/api/app";
import { getRfAc } from "@utils/account/acUtils.js";
import {
  maskUid,
  maskUidName,
  maskUidTail,
  uidItemTitle,
  uidItemValue,
} from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGShare from "@utils/share/TGShare.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";

const router = useRouter();
const hutaoStore = useHutaoStore();

const { account, cookie } = storeToRefs(useUserStore());
const { userName, isLogin: isLoginHutao, rewardEmail, maskedRewardEmail } = storeToRefs(hutaoStore);
const userTab = ref<number>(0);
const version = ref<string>();
const uidCur = ref<string>();
const uidList = shallowRef<Array<string>>();
const localAbyss = shallowRef<Array<TGApp.Sqlite.Abyss.TableTrans>>([]);
const tocItems = computed<Array<FloatingTocItem>>(() => {
  const selected = localAbyss.value.find((item) => item.id === userTab.value);
  if (!selected) return [];
  return [
    {
      id: `user-abyss-${selected.id}-overview`,
      label: "数据总览",
      icon: "mdi-chart-box-outline",
    },
    ...selected.floors.map((floor) => ({
      id: `user-abyss-${selected.id}-floor-${floor.id}`,
      label: `第${floor.id}层`,
      icon: "mdi-stairs",
      badge: floor.id,
    })),
  ];
});
const showStat = ref<boolean>(false);

onMounted(async () => {
  await showLoading.start("正在加载深渊数据");
  version.value = await getVersion();
  await TGLogger.Info("[UserAbyss][onMounted] 打开角色深渊页面");
  await showLoading.update("正在获取UID列表");
  await reloadUid();
  await showLoading.end();
  showSnackbar.success(`已加载${maskUid(uidCur.value)}的${localAbyss.value.length}条深渊数据`);
});

watch(() => uidCur.value, loadAbyss);
watch(
  () => account.value,
  async () => await reloadUid(),
);

function getMaxFloor(abyss: TGApp.Sqlite.Abyss.TableTrans): string {
  if (abyss.skippedFloor !== null && abyss.skippedFloor !== "") {
    return `${abyss.maxFloor}(${abyss.skippedFloor})`;
  }
  return `${abyss.maxFloor}`;
}

async function reloadUid(uid?: string): Promise<void> {
  uidList.value = await TSUserAbyss.getAllUid();
  if (uidList.value.length === 0) uidList.value = [account.value.gameUid];
  if (uidList.value.includes(account.value.gameUid)) {
    if (uid === undefined) uidCur.value = account.value.gameUid;
  } else {
    uidList.value = [account.value.gameUid, ...uidList.value];
    if (uid === undefined) uidCur.value = uidList.value[0];
  }
}

async function toCombat(): Promise<void> {
  await router.push({ name: "真境剧诗" });
}

async function toChallenge(): Promise<void> {
  await router.push({ name: "幽境危战" });
}

async function loadAbyss(): Promise<void> {
  if (uidCur.value === undefined || uidCur.value === "") return;
  localAbyss.value = await TSUserAbyss.getAbyss(uidCur.value);
  if (localAbyss.value.length > 0) userTab.value = localAbyss.value[0].id;
}

async function refreshAbyss(): Promise<void> {
  const refreshData = await getRfAc(
    uidCur.value,
    account.value,
    cookie.value,
    "Abyss.refreshAbyss",
  );
  if (!refreshData) return;
  const { account: rfAccount, cookie: rfCk } = refreshData;
  await TGLogger.Info("[Abyss][refreshAbyss] 更新深渊数据");
  await showLoading.start(`正在获取 ${maskUid(rfAccount.gameUid)} 的深渊数据`, "正在获取上期数据");
  let resP: TGApp.Game.Abyss.Response | undefined;
  try {
    resP = await recordReq.spiralAbyss(rfCk!, rfAccount, "2");
    if (resP.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${resP.retcode}] ${resP.message}`);
      await TGLogger.Warn(`[Abyss][refreshAbyss] 获取${rfAccount.gameUid}的上期深渊数据失败`);
      await TGLogger.Warn(`[Abyss][refreshAbyss] ${resP.retcode} ${resP.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取上期深渊数据失败：${errMsg}`);
    await TGLogger.Error(`[Abyss][refreshAbyss] 获取上期深渊数据异常`);
    await TGLogger.Error(`[Abyss][refreshAbyss] ${e}`);
    return;
  }
  await TGLogger.Info("[Abyss][refreshAbyss] 成功获取上期深渊数据");
  await showLoading.update("正在保存上期深渊数据");
  await TSUserAbyss.saveAbyss(rfAccount.gameUid, resP.data);
  await showLoading.update("正在获取本期深渊数据");
  let res: TGApp.Game.Abyss.Response | undefined;
  try {
    res = await recordReq.spiralAbyss(rfCk!, rfAccount, "1");
    if (res.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${res.retcode}] ${res.message}`);
      await TGLogger.Warn(`[Abyss][refreshAbyss] 获取${rfAccount.gameUid}的本期深渊数据失败`);
      await TGLogger.Warn(`[Abyss][refreshAbyss] ${res.retcode} ${res.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取本期深渊数据失败：${errMsg}`);
    await TGLogger.Error(`[Abyss][refreshAbyss] 获取本期深渊数据异常`);
    await TGLogger.Error(`[Abyss][refreshAbyss] ${e}`);
    return;
  }
  await showLoading.update("正在保存本期深渊数据");
  await TSUserAbyss.saveAbyss(rfAccount.gameUid, res.data);
  await TGLogger.Info(`[Abyss][refreshAbyss] 成功获取${rfAccount.gameUid}的本期深渊数据`);
  await showLoading.update("正在加载深渊数据");
  await reloadUid(uidCur.value);
  await loadAbyss();
  await showLoading.end();
  showSnackbar.success(`已加载${maskUid(rfAccount.gameUid)}的${localAbyss.value.length}条深渊数据`);
}

async function shareAbyss(): Promise<void> {
  await TGLogger.Info(`[UserAbyss][shareAbyss][${userTab.value}] 生成深渊数据分享图片`);
  const fileName = `【深渊数据】${userTab.value}-${maskUidName(account.value.gameUid)}`;
  const shareDom = document.querySelector<HTMLElement>(`#user-abyss-${userTab.value}`);
  if (shareDom === null) {
    showSnackbar.error("未找到深渊数据");
    await TGLogger.Error("[UserAbyss][shareAbyss] 未找到深渊数据");
    return;
  }
  await showLoading.start("正在生成图片", fileName, 0);
  try {
    await TGShare.modern(fileName, shareDom, 1.5, false, {
      ppx: 15,
      onProgress: showLoading.share(),
      onCloneNode: (cloned) => {
        if (!(cloned instanceof HTMLElement)) return;
        const attribution = cloned.querySelector<HTMLElement>(".uaw-share");
        if (attribution) attribution.style.zIndex = "0";
      },
    });
  } finally {
    await showLoading.end();
  }
  await TGLogger.Info(`[UserAbyss][shareAbyss][${userTab.value}] 生成深渊数据分享图片成功`);
}

async function deleteAbyss(): Promise<void> {
  if (uidCur.value === undefined || uidCur.value === "") {
    showSnackbar.warn("未选择游戏UID");
    return;
  }
  const delCheck = await showDialog.check(
    "确定删除数据？",
    `将清除${maskUidTail(uidCur.value)}的所有深渊数据`,
  );
  if (!delCheck) {
    showSnackbar.cancel("已取消删除");
    return;
  }
  await showLoading.start("正在删除深渊数据", `UID: ${maskUid(uidCur.value)}`);
  await TSUserAbyss.delAbyss(uidCur.value);
  await showLoading.end();
  showSnackbar.success(`已清除 ${maskUid(uidCur.value)} 的深渊数据`);
  await reloadUid();
  await loadAbyss();
}

type RewardEmailSelection = string | null | false;

async function selectRewardEmail(): Promise<RewardEmailSelection> {
  let selectedEmail = rewardEmail.value.trim();
  while (true) {
    if (selectedEmail === "") {
      const confirmed = await showDialog.checkF({
        title: "未设置深渊奖励邮箱",
        text: isLoginHutao.value
          ? "本期首次上传深渊数据可获赠3天祈愿服务时长。未填写邮箱会放弃本次奖励，之后重复上传无法补领。"
          : "本期首次上传深渊数据可获赠3天祈愿服务时长。未登录或未填写邮箱会放弃本次奖励，之后重复上传无法补领。",
        confirmLabel: "继续上传",
        cancelLabel: isLoginHutao.value ? "设置邮箱" : "取消",
        otcancel: true,
      });
      if (confirmed === true) return null;
      if (confirmed !== false || !isLoginHutao.value) {
        showSnackbar.cancel("已取消上传");
        return false;
      }
      const sessionId = hutaoStore.sessionId;
      await hutaoStore.editRewardEmail();
      if (sessionId !== hutaoStore.sessionId) return false;
      selectedEmail = rewardEmail.value.trim();
      if (selectedEmail === "") {
        showSnackbar.cancel("未设置奖励邮箱，已取消上传");
        return false;
      }
      continue;
    }

    const confirmed = await showDialog.checkF({
      title: "确认深渊奖励邮箱",
      text: `本次上传将关联 ${maskedRewardEmail.value}，请确认该邮箱属于当前胡桃通行证。`,
      confirmLabel: "确认上传",
      cancelLabel: "修改邮箱",
      otcancel: true,
    });
    if (confirmed === true) {
      if (rewardEmail.value.trim() === selectedEmail) return selectedEmail;
      showSnackbar.warn("奖励邮箱已变更，请重新确认后上传");
      return false;
    }
    if (confirmed === undefined) {
      showSnackbar.cancel("已取消上传");
      return false;
    }
    if (!isLoginHutao.value) {
      showSnackbar.cancel("未确认奖励邮箱，已取消上传");
      return false;
    }
    const sessionId = hutaoStore.sessionId;
    await hutaoStore.editRewardEmail();
    if (sessionId !== hutaoStore.sessionId) return false;
    const updatedEmail = rewardEmail.value.trim();
    if (updatedEmail === selectedEmail) {
      showSnackbar.cancel("奖励邮箱未修改，已取消上传");
      return false;
    }
    if (updatedEmail === "") {
      showSnackbar.cancel("未设置奖励邮箱，已取消上传");
      return false;
    }
    selectedEmail = updatedEmail;
  }
}

async function uploadAbyss(): Promise<void> {
  await TGLogger.Info("[Abyss][uploadAbyss] 上传深渊数据");
  const maxId = Math.max(...localAbyss.value.map((i) => i.id));
  const abyssData = localAbyss.value.find((item) => item.id === maxId);
  if (!abyssData) {
    showSnackbar.warn("未找到深渊数据");
    await TGLogger.Warn("[Abyss][uploadAbyss] 未找到深渊数据");
    return;
  }
  if (!Hutao.Abyss.utils.hasCompleteRankData(abyssData)) {
    showSnackbar.warn("深渊统计数据不完整，无法上传");
    await TGLogger.Warn("[Abyss][uploadAbyss] 深渊排行数据不完整，取消上传");
    return;
  }
  const maxFloor = Number(abyssData.maxFloor.split("-")[0]);
  if (isNaN(maxFloor) || maxFloor <= 9) {
    showSnackbar.warn("尚未完成深渊，请完成深渊后重试！");
    await TGLogger.Warn(`[Abyss][uploadAbyss] 尚未完成深渊 ${abyssData.maxFloor}`);
    return;
  }
  const startTime = new Date(abyssData.startTime).getTime();
  const endTime = new Date(abyssData.endTime).getTime();
  const nowTime = new Date().getTime();
  if (nowTime < startTime || nowTime > endTime) {
    showSnackbar.warn("非最新深渊数据，请刷新深渊数据后重试！");
    await TGLogger.Warn("[Abyss][uploadAbyss] 非最新深渊数据");
    return;
  }
  const gcFind = await TSUserAccount.game.getAccountByGid(uidCur.value!.toString());
  if (!gcFind) {
    showSnackbar.warn(`未找到 ${maskUid(uidCur.value)} 对应 UID，无法刷新角色数据进行上传`);
    return;
  }
  const acFind = await TSUserAccount.account.getAccount(gcFind.uid);
  if (!acFind) {
    showSnackbar.warn(`未找到 ${maskUid(uidCur.value)} 对应 CK，无法刷新角色数据进行上传`);
    return;
  }
  const uploadSessionId = hutaoStore.sessionId;
  const selectedRewardEmail = await selectRewardEmail();
  if (selectedRewardEmail === false) return;
  await showLoading.start(
    `正在上传 ${maskUid(gcFind.gameUid)} 的深渊数据`,
    `期数：${abyssData.id}`,
  );
  const transAbyss = Hutao.Abyss.utils.transData(abyssData);
  const check = await refreshAvatars(acFind.cookie!, gcFind);
  if (!check) {
    await showLoading.end();
    return;
  }
  let roles: Array<TGApp.Sqlite.Character.TableTrans> | undefined;
  try {
    roles = await TSUserAvatar.getAvatars(Number(gcFind.gameUid));
    if (!roles) {
      await showLoading.end();
      showSnackbar.warn("未找到角色数据");
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取角色数据失败：${errMsg}`);
    await TGLogger.Error(`[Abyss][uploadAbyss] 获取角色数据异常：${errMsg}`);
    return;
  }
  await showLoading.update("正在转换角色数据");
  transAbyss.Avatars = Hutao.Abyss.utils.transAvatars(roles);
  await showLoading.update("正在上传深渊数据");
  if (
    uploadSessionId !== hutaoStore.sessionId ||
    (selectedRewardEmail ?? "") !== rewardEmail.value.trim()
  ) {
    await showLoading.end();
    showSnackbar.warn("胡桃云账号或奖励邮箱已变更，请重新确认后上传");
    return;
  }
  transAbyss.ReservedUserName = selectedRewardEmail;
  try {
    const res = await Hutao.Abyss.upload(transAbyss);
    if (res.retcode !== 0) {
      await showLoading.end();
      showSnackbar.warn(`[${res.retcode}]${res.message}`);
      await TGLogger.Warn(`[Abyss][uploadAbyss] 上传深渊数据失败：${res.retcode} ${res.message}`);
      return;
    }
    showSnackbar.success(res.message ?? "上传深渊数据成功");
    await TGLogger.Info("[Abyss][uploadAbyss] 上传深渊数据成功");
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`上传深渊数据失败：${errMsg}`);
    await TGLogger.Error(`[Abyss][uploadAbyss] 上传深渊数据异常：${errMsg}`);
    return;
  }
  if (selectedRewardEmail !== null && isLoginHutao.value) {
    await showLoading.update("正在刷新胡桃云数据");
    await new Promise<void>((resolve) => setTimeout(resolve, 5000));
    try {
      await hutaoStore.tryRefreshInfo();
    } catch (e) {
      const errMsg = TGHttps.getErrMsg(e);
      showSnackbar.error(`刷新胡桃云数据失败：${errMsg}`);
      await TGLogger.Error(`[Abyss][uploadAbyss] 刷新胡桃云数据异常：${errMsg}`);
    }
  }
  await showLoading.end();
}

async function refreshAvatars(
  ck: TGApp.App.Account.Cookie,
  ac: TGApp.Sqlite.Account.Game,
): Promise<boolean> {
  await showLoading.update("正在更新角色数据");
  let indexResp: TGApp.Game.Record.Resp | undefined;
  try {
    indexResp = await recordReq.index(ck, ac, 1);
    if (indexResp.retcode !== 0) {
      await showLoading.update("角色更新失败");
      showSnackbar.error(`[${indexResp.retcode}] ${indexResp.message}`);
      await TGLogger.Warn(`[Abyss][refreshAvatars] ${indexResp.retcode}-${indexResp.message}`);
      await showLoading.end();
      return false;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取战绩数据异常: ${errMsg}`);
    await TGLogger.Error(`[Abyss][refreshAvatars] 获取战绩异常`);
    await TGLogger.Error(`[Abyss][refreshAvatars] ${e}`);
    return false;
  }
  await showLoading.update("正在更新角色列表");
  let listResp: TGApp.Game.Avatar.ListResp | undefined;
  try {
    listResp = await recordReq.character.list(ck, ac);
    if (listResp.retcode !== 0) {
      await showLoading.update("角色列表更新失败");
      showSnackbar.error(`[${listResp.retcode}] ${listResp.message}`);
      await TGLogger.Warn(`[Abyss][refreshAvatars] ${listResp.retcode} ${listResp.message}`);
      await showLoading.end();
      return false;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取角色列表异常: ${errMsg}`);
    await TGLogger.Error(`[Abyss][refreshAvatars] 获取角色列表异常`);
    await TGLogger.Error(`[Abyss][refreshAvatars] ${e}`);
    return false;
  }
  const idList = listResp.data.list.map((i) => i.id.toString());
  await showLoading.update(`正在获取 ${idList.length} 个角色详情`);
  let tpsResp: TGApp.Game.Avatar.TpsResp | null = null;
  let detailResp: TGApp.Game.Avatar.DetailResp | undefined;
  try {
    detailResp = await recordReq.character.detail(ck, ac, idList);
    if (detailResp.retcode !== 0) {
      await showLoading.update("角色详情获取失败");
      showSnackbar.error(`[${detailResp.retcode}] ${detailResp.message}`);
      await TGLogger.Warn(`[Abyss][refreshAvatars] ${detailResp.retcode} ${detailResp.message}`);
      await showLoading.end();
      return false;
    }
    if (detailResp.data.list.some((detail) => detail.unlock_tps)) {
      tpsResp = await recordReq.character.tps(ck, ac);
      if (tpsResp.retcode !== 0) {
        await showLoading.update("角色详情获取失败");
        showSnackbar.error(`[${tpsResp.retcode}] ${tpsResp.message}`);
        await TGLogger.Warn(`[Abyss][refreshAvatars] ${tpsResp.retcode} ${tpsResp.message}`);
        await showLoading.end();
        return false;
      }
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取角色详情异常: ${errMsg}`);
    await TGLogger.Error(`[Abyss][refreshAvatars] 获取角色详情异常`);
    await TGLogger.Error(`[Abyss][refreshAvatars] ${e}`);
    return false;
  }
  await showLoading.update("正在保存角色数据");
  await TSUserAvatar.saveAvatars(
    ac.gameUid,
    detailResp.data.list,
    tpsResp === null ? null : tpsResp.data,
  );
  return true;
}
</script>
<style lang="css" scoped>
.uat-left {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  margin-left: 12px;
  gap: 8px;
}

.uat-title {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 4px;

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

.uat-acts {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  margin-right: 12px;
  gap: 8px;
}

.ua-btn {
  background: var(--tgc-btn-1);
  color: var(--btn-text);

  img {
    width: 24px;
    height: 24px;
    margin-right: 4px;
    object-fit: contain;
  }
}

.uat-extension {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  justify-content: space-between;
  padding-right: 16px;
  padding-left: 16px;
  margin-bottom: 4px;
}

.uat-extension-right {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 8px;
}

.uat-hutao-account {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 2px 4px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tgc-od-red);
  column-gap: 4px;

  img {
    width: 20px;
    height: 20px;
    object-fit: contain;
  }
}

.ua-box {
  display: flex;
  height: calc(100vh - 144px);
  align-items: flex-start;
  justify-content: center;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
}

.ua-tabs-box {
  max-width: 200px;
  max-height: 100%;
  overflow-y: auto;
}

.ua-tab {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  row-gap: 2px;

  .ua-tab-head {
    display: flex;
    width: 100%;
    align-items: center;
    column-gap: 4px;
  }

  .ua-tab-name {
    overflow: hidden;
    min-width: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ua-tab-floor,
  .ua-tab-record {
    flex-shrink: 0;
    color: var(--tgc-yellow-1);
    font-family: var(--font-title);
    font-size: 12px;
    font-weight: normal;
  }

  .ua-tab-record {
    display: flex;
    align-items: center;
    column-gap: 4px;

    img {
      width: 16px;
      height: 16px;
      object-fit: contain;
    }
  }

  .ua-tab-time {
    font-size: 10px;
    opacity: 0.6;
    white-space: nowrap;
  }
}

.ua-window {
  overflow: hidden;
  width: 100%;
  height: 100%;
  padding: 8px;
  border-radius: 4px;
  background: var(--app-page-bg);
}

.ua-window-item {
  height: 100%;
  box-sizing: border-box;
  overflow-y: auto;
}

.uaw-i-ref {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.uaw-top {
  display: flex;
  width: 100%;
  align-items: flex-end;
  justify-content: space-between;
}

.uaw-title {
  display: flex;
  align-items: center;
  color: var(--common-text-title);
  column-gap: 4px;
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  white-space: nowrap;
}

.uaw-title :nth-child(2n) {
  color: var(--tgc-yellow-1);
}

.uaw-share {
  z-index: -1;
  font-size: 12px;
  opacity: 0.8;
  white-space: nowrap;
}

.uaw-period {
  white-space: nowrap;
}

.uaw-o-box {
  display: grid;
  width: 100%;
  gap: 8px;
  grid-template-columns: repeat(3, 1fr);
}

.uaw-d-box {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ua-empty {
  position: absolute;
  top: 0;
  left: 0;
  display: flex;
  width: 100%;
  height: 100%;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 1.5rem;
  font-weight: normal;
  row-gap: 12px;
}

.danger-btn {
  color: var(--tgc-od-red);
}
</style>
