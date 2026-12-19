<!-- 真境剧诗页面 -->
<template>
  <v-app-bar>
    <template #prepend>
      <div class="uct-left">
        <div class="uct-title">
          <img alt="icon" src="/UI/nav/userCombat.webp" />
          <span>幻想真境剧诗</span>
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
        <v-btn class="uc-btn" variant="elevated" @click="toAbyss()">
          <img alt="abyss" src="/UI/nav/userAbyss.webp" />
          <span>深境螺旋</span>
        </v-btn>
        <v-btn class="uc-btn" variant="elevated" @click="toChallenge()">
          <img alt="challenge" src="/UI/nav/userChallenge.webp" />
          <span>幽境危战</span>
        </v-btn>
      </div>
    </template>
    <template #append>
      <div class="uct-right">
        <v-btn
          :disabled="localCombat.length === 0"
          class="uc-btn"
          prepend-icon="mdi-share"
          variant="elevated"
          @click="shareCombat()"
        >
          分享
        </v-btn>
        <v-btn
          class="uc-btn"
          prepend-icon="mdi-refresh"
          variant="elevated"
          @click="refreshCombat()"
        >
          刷新
        </v-btn>
        <v-btn
          class="uc-btn danger-btn"
          prepend-icon="mdi-delete"
          variant="elevated"
          @click="deleteCombat()"
        >
          删除
        </v-btn>
      </div>
    </template>
    <template #extension>
      <div class="uct-extension">
        <div class="uct-extension-left">
          <v-btn class="uc-btn" variant="elevated" @click="loadWiki()">
            <img alt="abyss" src="/platforms/other/hutao.webp" />
            <span>统计数据</span>
          </v-btn>
          <v-btn class="uc-btn" variant="elevated" @click="loadCharMaster()">
            <img alt="char" src="/UI/combat/charMaster.webp" />
            <span>绘想游迹</span>
          </v-btn>
          <v-btn class="uc-btn" variant="elevated" @click="loadTarot()">
            <img alt="char" src="/UI/combat/tarotDefault.webp" />
            <span>月谕圣牌</span>
          </v-btn>
        </div>
        <div class="uct-extension-right">
          <div class="uct-hutao-account">
            <template v-if="isLoginHutao">
              <img alt="胡桃云" src="/platforms/other/hutao.webp" />
              <span>{{ userName }}</span>
            </template>
            <THutaoLogin v-else />
          </div>
          <v-btn
            class="uc-btn"
            prepend-icon="mdi-cloud-upload"
            variant="elevated"
            @click="uploadCombat()"
          >
            上传
          </v-btn>
        </div>
      </div>
    </template>
  </v-app-bar>
  <div class="uc-box">
    <v-tabs
      v-if="localCombat.length > 0"
      v-model="userTab"
      :height="64"
      center-active
      class="uc-tabs-box"
      direction="vertical"
    >
      <v-tab v-for="item in localCombat" :key="item.id" :value="item.id">
        <span class="ucc-tab">
          <span class="ucc-tab-head">
            <span class="ucc-tab-name">No.{{ item.id }}</span>
            <span
              v-if="item.hasData || item.hasDetailData"
              :title="gameEnum.combat.diffDesc(item.stat.difficulty_id)"
              class="ucc-tab-difficulty"
            >
              {{ gameEnum.combat.diffDesc(item.stat.difficulty_id) }}
            </span>
          </span>
          <span
            v-if="(item.hasData || item.hasDetailData) && item.stat.get_medal_round_list.length > 0"
            :aria-label="`获得星章 ${item.stat.medal_num}`"
            class="ucc-tab-medals"
            role="img"
          >
            <img
              v-for="(medal, index) in item.stat.get_medal_round_list"
              :key="index"
              :alt="medal === 1 ? '已获得' : '未获得'"
              :class="{ 'is-unearned': medal === 0 }"
              :src="`/icon/combat/${index < 10 ? 'star' : 'tarot'}_${medal}.webp`"
              :title="index < 10 ? `第${index + 1}幕` : `圣牌${index - 9}`"
            />
          </span>
          <span class="ucc-tab-time">
            {{ item.startTime.slice(0, 10) }} ~ {{ item.endTime.slice(0, 10) }}
          </span>
        </span>
      </v-tab>
    </v-tabs>
    <v-window v-model="userTab" class="uc-window" direction="vertical">
      <v-window-item
        v-for="item in localCombat"
        :key="item.id"
        :value="item.id"
        class="uc-window-item"
      >
        <div :class="userTab === item.id ? 'ucw-i-ref active' : 'ucw-i-ref'">
          <TucOverview
            :anchorId="`combat-${item.id}-overview`"
            :data="item"
            :showShareInfo
            :version
          />
          <TucAvatars :id="`combat-${item.id}-avatars`" :model-value="item.detail.backup_avatars" />
          <div class="ucw-rounds">
            <TucRound
              v-for="(round, index) in item.detail.rounds_data"
              :anchorId="`combat-${item.id}-round-${round.round_id}-${index}`"
              :id="item.id"
              :key="round.round_id"
              :round
              :uid="item.uid"
            />
          </div>
        </div>
      </v-window-item>
      <div v-show="localCombat.length === 0" class="ucm-empty">
        <img alt="empty" src="/UI/app/empty.webp" />
        <span>暂无数据，请尝试刷新</span>
      </div>
    </v-window>
  </div>
  <TFloatingToc :items="tocItems" label="幻想真境剧诗目录" />
  <TucOvStat v-model="showStat" :data="cloudCombat" />
  <TucOvChar v-model="showChar" :data="charMasters" :uid="uidCur" />
  <TucOvTarot v-model="showTarot" :data="tarotStat" :uid="uidCur" />
</template>
<script lang="ts" setup>
import TFloatingToc, { type FloatingTocItem } from "@comp/app/t-floating-toc.vue";
import THutaoLogin from "@comp/app/t-hutao-login.vue";
import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import TucAvatars from "@comp/userCombat/tuc-avatars.vue";
import TucOvChar from "@comp/userCombat/tuc-ov-char.vue";
import TucOvStat from "@comp/userCombat/tuc-ov-stat.vue";
import TucOvTarot from "@comp/userCombat/tuc-ov-tarot.vue";
import TucOverview from "@comp/userCombat/tuc-overview.vue";
import TucRound from "@comp/userCombat/tuc-round.vue";
import gameEnum from "@enum/game.js";
import Hutao from "@Hutao/index.js";
import recordReq from "@req/recordReq.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import TSUserCombat from "@Sqlm/userCombat.js";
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
import { computed, nextTick, onMounted, ref, shallowRef, watch } from "vue";
import { useRouter } from "vue-router";

const router = useRouter();
const hutaoStore = useHutaoStore();

const { account, cookie } = storeToRefs(useUserStore());
const { userName, isLogin: isLoginHutao } = storeToRefs(hutaoStore);

const userTab = ref<number>(0);
const version = ref<string>();
const showShareInfo = ref<boolean>(false);
const uidCur = ref<string>();
const uidList = shallowRef<Array<string>>();
const localCombat = shallowRef<Array<TGApp.Sqlite.Combat.TableTrans>>([]);
const tocItems = computed<Array<FloatingTocItem>>(() => {
  const selected = localCombat.value.find((item) => item.id === userTab.value);
  if (!selected || (!selected.hasData && !selected.hasDetailData)) return [];

  const prefix = `combat-${selected.id}`;
  const items: Array<FloatingTocItem> = [
    {
      id: `${prefix}-overview`,
      label: "数据概览",
      icon: "mdi-chart-box-outline",
    },
  ];
  if (selected.detail.backup_avatars.length > 0) {
    items.push({
      id: `${prefix}-avatars`,
      label: "出战角色",
      icon: "mdi-account-group-outline",
    });
  }
  for (const [index, round] of selected.detail.rounds_data.entries()) {
    const isTarotRound = round.is_tarot === true && round.tarot_serial_no !== undefined;
    items.push({
      id: `${prefix}-round-${round.round_id}-${index}`,
      label: isTarotRound ? `圣牌挑战·${round.tarot_serial_no}` : `第${round.round_id}幕`,
      icon: isTarotRound ? "mdi-cards-outline" : "mdi-sword-cross",
      badge: isTarotRound ? round.tarot_serial_no : round.round_id,
    });
  }
  return items;
});

const showStat = ref<boolean>(false);
const cloudCombat = shallowRef<TGApp.Plugins.Hutao.Combat.Data>();
const showChar = ref<boolean>(false);
const charMasters = shallowRef<Array<TGApp.Game.Combat.CharMaster>>([]);
const showTarot = ref<boolean>(false);
const tarotStat = shallowRef<TGApp.Game.Combat.TarotState>();

onMounted(async () => {
  await showLoading.start("正在加载剧诗数据");
  version.value = await getVersion();
  await TGLogger.Info("[UserCombat][onMounted] 打开真境剧诗页面");
  await showLoading.update("正在加载UID列表");
  await reloadUid();
  await showLoading.end();
});

watch(() => uidCur.value, loadCombat);
watch(
  () => account.value,
  async () => await reloadUid(),
);

async function toAbyss(): Promise<void> {
  await router.push({ name: "深境螺旋" });
}

async function toChallenge(): Promise<void> {
  await router.push({ name: "幽境危战" });
}

async function hideAllOverlay(): Promise<void> {
  if (showTarot.value) {
    showTarot.value = false;
    await new Promise<void>((resolve) => setTimeout(resolve, 500));
  }
  if (showChar.value) {
    showChar.value = false;
    await new Promise<void>((resolve) => setTimeout(resolve, 500));
  }
  if (showStat.value) {
    showStat.value = false;
    await new Promise<void>((resolve) => setTimeout(resolve, 500));
  }
}

async function loadWiki(): Promise<void> {
  await showLoading.start("正在加载统计数据");
  try {
    const res = await Hutao.Combat.data();
    if (res.retcode !== 0) {
      showSnackbar.warn(`[${res.retcode}] ${res.message}`);
      await TGLogger.Warn(`[Combat][loadWiki] ${res.retcode} ${res.message}`);
    } else {
      cloudCombat.value = res.data;
      showSnackbar.success("成功获取统计数据");
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取统计数据失败：${errMsg}`);
    await TGLogger.Error(`[Combat][loadWiki] 获取统计数据异常：${errMsg}`);
  }
  await hideAllOverlay();
  await showLoading.end();
  showStat.value = true;
}

async function reloadUid(uid?: string): Promise<void> {
  uidList.value = await TSUserCombat.getAllUid();
  if (uidList.value.length === 0) uidList.value = [account.value.gameUid];
  if (uidList.value.includes(account.value.gameUid)) {
    if (uid === undefined) uidCur.value = account.value.gameUid;
  } else {
    uidList.value = [account.value.gameUid, ...uidList.value];
    if (uid === undefined) uidCur.value = uidList.value[0];
  }
}

async function loadCombat(): Promise<void> {
  localCombat.value = [];
  if (uidCur.value === undefined || uidCur.value === "") return;
  localCombat.value = await TSUserCombat.getCombat(uidCur.value);
  if (localCombat.value.length > 0) userTab.value = localCombat.value[0].id;
}

async function refreshCombat(): Promise<void> {
  const refreshData = await getRfAc(
    uidCur.value,
    account.value,
    cookie.value,
    "Combat.refreshCombat",
  );
  if (!refreshData) return;
  const { account: rfAccount, cookie: rfCk } = refreshData;
  await TGLogger.Info("[Combat][refreshCombat] 更新剧诗数据");
  await showLoading.start(`正在获取${maskUid(rfAccount.gameUid)}的剧诗数据`);
  let resp: TGApp.Game.Combat.CombatResp | undefined;
  try {
    resp = await recordReq.combat.base(rfCk!, rfAccount);
    if (resp.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[Combat][refreshCombat] 获取${rfAccount.gameUid}的剧诗数据失败`);
      await TGLogger.Warn(`[Combat][refreshCombat] ${resp.retcode} ${resp.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取剧诗数据失败：${errMsg}`);
    await TGLogger.Error(`[Combat][refreshCombat] 获取剧诗数据异常`);
    await TGLogger.Error(`[Combat][refreshCombat] ${e}`);
    return;
  }
  if (!resp.data.is_unlock) {
    await showLoading.end();
    showSnackbar.warn("用户未解锁幻想真境剧诗");
    return;
  }
  await showLoading.update("正在保存剧诗数据");
  for (const combat of resp.data.data) {
    await showLoading.update("正在保存剧诗数据");
    await TSUserCombat.saveCombat(rfAccount.gameUid, combat);
  }
  await showLoading.update("正在加载剧诗数据");
  await reloadUid(uidCur.value);
  await loadCombat();
  await showLoading.end();
}

async function loadCharMaster(): Promise<void> {
  const gcFind = await TSUserAccount.game.getAccountByGid(uidCur.value!.toString());
  if (!gcFind) {
    showSnackbar.warn(`未找到 ${maskUid(uidCur.value)} 对应 UID，无法获取对应游迹数据`);
    return;
  }
  const acFind = await TSUserAccount.account.getAccount(gcFind.uid);
  if (!acFind) {
    showSnackbar.warn(`未找到 ${maskUid(uidCur.value)} 对应 CK，无法获取对应游迹数据`);
    return;
  }
  await TGLogger.Info("[Combat][loadCharMaster] 获取绘想游迹数据");
  await showLoading.start(`正在获取${maskUid(gcFind.gameUid)}的绘想游迹数据`);
  let resp: TGApp.Game.Combat.CharResp | undefined;
  try {
    resp = await recordReq.combat.char(acFind.cookie!, gcFind);
    if (resp.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[Combat][loadCharMaster] 获取${gcFind.gameUid}的剧诗数据失败`);
      await TGLogger.Warn(`[Combat][loadCharMaster] ${resp.retcode} ${resp.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取绘想游迹数据失败：${errMsg}`);
    await TGLogger.Error(`[Combat][loadCharMaster] 获取绘想游迹数据异常`);
    await TGLogger.Error(`[Combat][loadCharMaster] ${e}`);
    return;
  }
  if (!resp.data.is_unlock) {
    await showLoading.end();
    showSnackbar.warn("用户未解锁绘想游迹");
    return;
  }
  charMasters.value = resp.data.list;
  showSnackbar.success(`成功获取 ${maskUid(uidCur.value)} 的绘想游迹数据`);
  await hideAllOverlay();
  await showLoading.end();
  showChar.value = true;
}

async function loadTarot(): Promise<void> {
  const gcFind = await TSUserAccount.game.getAccountByGid(uidCur.value!.toString());
  if (!gcFind) {
    showSnackbar.warn(`未找到 ${maskUid(uidCur.value)} 对应 UID，无法获取对应圣牌数据`);
    return;
  }
  const acFind = await TSUserAccount.account.getAccount(gcFind.uid);
  if (!acFind) {
    showSnackbar.warn(`未找到 ${maskUid(uidCur.value)} 对应 CK，无法获取对应圣牌数据`);
    return;
  }
  await TGLogger.Info("[Combat][loadTarot] 获取月谕圣牌数据");
  await showLoading.start(`正在获取${maskUid(gcFind.gameUid)}的月谕圣牌数据`);
  let res: TGApp.Game.Combat.CombatResp | undefined;
  try {
    res = await recordReq.combat.base(acFind.cookie!, gcFind);
    if (res.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${res.retcode}] ${res.message}`);
      await TGLogger.Warn(`[Combat][loadTarot] 获取${gcFind.gameUid}的月谕圣牌数据失败`);
      await TGLogger.Warn(`[Combat][loadTarot] ${res.retcode} ${res.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.end();
    showSnackbar.error(`获取月谕圣牌数据失败：${errMsg}`);
    await TGLogger.Error(`[Combat][loadTarot] 获取月谕圣牌数据异常`);
    await TGLogger.Error(`[Combat][loadTarot] ${e}`);
    return;
  }
  if (!res.data.is_unlock) {
    await showLoading.end();
    showSnackbar.warn("用户未解锁幻想真境剧诗");
    return;
  }
  tarotStat.value = res.data.tarot_card_state;
  showSnackbar.success(`成功获取${maskUid(uidCur.value)}的月谕圣牌数据`);
  await hideAllOverlay();
  await showLoading.end();
  showTarot.value = true;
}

async function shareCombat(): Promise<void> {
  await TGLogger.Info(`[UserCombat][shareCombat][${userTab.value}] 生成剧诗数据分享图片`);
  const fileName = `【真境剧诗】${userTab.value}-${maskUidName(uidCur.value)}`;
  const shareDom = document.querySelector<HTMLElement>(`.ucw-i-ref.active`);
  if (shareDom === null) {
    showSnackbar.error("未找到分享数据");
    await TGLogger.Warn(`[UserCombat][shareCombat][${userTab.value}] 未找到分享数据`);
    return;
  }
  await showLoading.start("正在生成图片", fileName);
  showShareInfo.value = true;
  await nextTick();
  try {
    await TGShare.modern(fileName, shareDom, 2.0, false, { ppx: 12 });
  } finally {
    showShareInfo.value = false;
    await showLoading.end();
  }
  await TGLogger.Info(`[UserCombat][shareCombat][${userTab.value}] 生成剧诗数据分享图片成功`);
}

async function deleteCombat(): Promise<void> {
  if (uidCur.value === undefined || uidCur.value === "") {
    showSnackbar.error("未找到符合条件的数据!");
    return;
  }
  const delCheck = await showDialog.check(
    "确定删除数据？",
    `将清除${maskUidTail(uidCur.value)}的所有剧诗数据`,
  );
  if (!delCheck) {
    showSnackbar.cancel("已取消删除");
    return;
  }
  await showLoading.start("正在删除剧诗数据", `UID: ${maskUid(uidCur.value)}`);
  await TSUserCombat.delCombat(uidCur.value);
  showSnackbar.success(`已清除 ${maskUid(uidCur.value)} 的剧诗数据`);
  await showLoading.update("正在加载剧诗数据");
  await reloadUid();
  await loadCombat();
  await showLoading.end();
}

async function uploadCombat(): Promise<void> {
  if (!userName.value || userName.value === "") {
    const check = await showDialog.check("确定上传？", "未设置胡桃云账号");
    if (!check) return;
  }
  await TGLogger.Info("[UserCombat][uploadCombat] 上传剧诗数据");
  const maxId = Math.max(...localCombat.value.map((i) => i.id));
  const combatData = localCombat.value.find((item) => item.id === maxId);
  if (!combatData) {
    showSnackbar.error("未找到剧诗数据");
    await TGLogger.Warn("[UserCombat][uploadCombat] 未找到深渊数据");
    return;
  }
  if (!combatData.hasDetailData) {
    showSnackbar.error("未获取到详情数据");
    await TGLogger.Warn(`[UserCombat][uploadCombat] 未获取到详细数据`);
    return;
  }
  const startTime = new Date(combatData.startTime).getTime();
  const endTime = new Date(combatData.endTime).getTime();
  const nowTime = new Date().getTime();
  if (nowTime < startTime || nowTime > endTime) {
    showSnackbar.warn("非最新剧诗数据，请刷新剧诗数据后重试！");
    await TGLogger.Warn("[UserCombat][uploadCombat] 非最新剧诗数据");
    return;
  }
  try {
    await showLoading.start("正在上传剧诗数据");
    const transCombat = Hutao.Combat.trans(combatData);
    const res = await Hutao.Combat.upload(transCombat);
    if (res.retcode === 0) {
      showSnackbar.success(res.message ?? "上传剧诗数据成功");
      await TGLogger.Info("[UserCombat][uploadCombat] 上传剧诗数据成功");
    } else {
      showSnackbar.warn(`[${res.retcode}]${res.message}`);
      await TGLogger.Warn(
        `[UserCombat][uploadCombat] 上传剧诗数据失败：${res.retcode} ${res.message}`,
      );
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`上传剧诗数据失败：${errMsg}`);
    await TGLogger.Error(`[UserCombat][uploadCombat] 上传剧诗数据异常：${errMsg}`);
  }
  await showLoading.end();
}
</script>
<style lang="scss" scoped>
.uct-left {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-left: 12px;
  gap: 8px;
}

.uct-title {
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

.uct-extension {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  justify-content: space-between;
  padding: 4px 16px 8px;
  margin-bottom: 4px;
}

.uct-extension-left {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 8px;
}

.uct-extension-right {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 8px;
}

.uct-hutao-account {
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

.uct-right {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-right: 12px;
  gap: 8px;
}

.uc-btn {
  background: var(--tgc-btn-1);
  color: var(--btn-text);
  font-family: var(--font-text);

  img {
    height: 24px;
    margin-right: 4px;
    object-fit: contain;
  }
}

.uc-box {
  position: relative;
  display: flex;
  height: calc(100vh - 144px);
  align-items: flex-start;
  justify-content: center;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  box-shadow: 0 2px 8px var(--common-shadow-1);
}

.uc-tabs-box {
  max-width: 200px;
  max-height: 100%;
  overflow-y: auto;
}

.ucc-tab {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  row-gap: 2px;
}

.ucc-tab-head {
  display: flex;
  width: 100%;
  align-items: center;
  column-gap: 4px;
}

.ucc-tab-name {
  overflow: hidden;
  min-width: 0;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ucc-tab-difficulty {
  flex-shrink: 0;
  color: var(--tgc-yellow-1);
  font-family: var(--font-title);
  font-size: 12px;
  font-weight: normal;
  white-space: nowrap;
}

.ucc-tab-medals {
  display: flex;
  width: 100%;
  align-items: center;

  img {
    width: 12px;
    min-width: 0;
    height: 12px;
    object-fit: contain;

    &.is-unearned {
      filter: invert(0.4);
    }
  }
}

.dark .ucc-tab-medals img.is-unearned {
  filter: unset;
}

.ucc-tab-time {
  font-size: 10px;
  opacity: 0.6;
  white-space: nowrap;
}

.uc-window {
  overflow: hidden;
  width: 100%;
  height: 100%;
  padding: 12px;
  background: var(--app-page-bg);
  border-bottom-right-radius: 8px;
  border-top-right-radius: 8px;
}

.uc-window-item {
  overflow: hidden auto;
  height: 100%;
}

.ucw-i-ref {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ucw-rounds {
  display: flex;
  width: 100%;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  row-gap: 12px;
}

.ucm-empty {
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
