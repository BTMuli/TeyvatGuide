<!-- 首页近期活动组件 -->
<template>
  <THomeCard :append="hasGameAccount" :shareScale="2" title="近期活动">
    <template #title-action>
      <button
        aria-label="刷新"
        class="tp-refresh tg-icon-button"
        title="刷新"
        type="button"
        @click="handleRefresh()"
      >
        <v-icon aria-hidden="true" size="small">mdi-refresh</v-icon>
      </button>
    </template>
    <template v-if="hasGameAccount" #title-append>
      <v-switch v-model="isUserPos" class="tp-switch"></v-switch>
      <span>{{ isUserPos ? "用户" : "百科" }}</span>
    </template>
    <template #default>
      <div v-show="!isUserPos" class="tp-grid">
        <PhPosObc v-for="(card, index) in obsPos" :key="index" :pos="card" />
      </div>
      <div v-show="isUserPos" class="tp-grid">
        <PhPosUser
          v-for="(card, index) in userPos"
          :key="index"
          :pos="card"
          @click-m="handleMaterial"
        />
      </div>
    </template>
  </THomeCard>
  <PboMaterial
    v-model="showMaterial"
    eyebrow="近期活动"
    topOffset="64px"
    :data="curMaterial"
    :uid="Number(account.gameUid)"
  >
    <template v-if="canSwitchReward" #left>
      <v-btn
        :disabled="!canSwitchPrev"
        aria-label="上一个奖励"
        class="tp-reward-arrow"
        icon="mdi-chevron-left"
        title="上一个奖励"
        variant="flat"
        @click="switchReward(false)"
      />
    </template>
    <template v-if="canSwitchReward" #right>
      <v-btn
        :disabled="!canSwitchNext"
        aria-label="下一个奖励"
        class="tp-reward-arrow"
        icon="mdi-chevron-right"
        title="下一个奖励"
        variant="flat"
        @click="switchReward(true)"
      />
    </template>
  </PboMaterial>
  <ToCalendar v-model="showCalendar" :item="curItemC" src="近期活动">
    <template v-if="canSwitchReward" #left>
      <v-btn
        :disabled="!canSwitchPrev"
        aria-label="上一个奖励"
        class="tp-reward-arrow"
        icon="mdi-chevron-left"
        title="上一个奖励"
        variant="flat"
        @click="switchReward(false)"
      />
    </template>
    <template v-if="canSwitchReward" #right>
      <v-btn
        :disabled="!canSwitchNext"
        aria-label="下一个奖励"
        class="tp-reward-arrow"
        icon="mdi-chevron-right"
        title="下一个奖励"
        variant="flat"
        @click="switchReward(true)"
      />
    </template>
  </ToCalendar>
</template>
<script lang="ts" setup>
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import PboMaterial from "@comp/pageBag/pbo-material.vue";
import ToCalendar from "@comp/pageHome/ph-calendar-overlay.vue";
import PhPosObc from "@comp/pageHome/ph-pos-obc.vue";
import PhPosUser from "@comp/pageHome/ph-pos-user.vue";
import miscReq from "@req/miscReq.js";
import recordReq from "@req/recordReq.js";
import takumiReq from "@req/takumiReq.js";
import TSUserBagMaterial from "@Sqlm/userBagMaterial.js";
import useHomeStore from "@store/home.js";
import useUserStore from "@store/user.js";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getWebAccountCookies } from "@utils/account/accountCookie.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef, watch } from "vue";

import THomeCard from "./ph-comp-card.vue";

import { AppCalendarData, WikiMaterialData } from "@/data/index.js";
import type { MaterialInfo } from "@/pages/common/PageBagMaterial.vue";

type TPositionEmits = { success: [] };

const { cookie, account, hasGameAccount } = storeToRefs(useUserStore());
const homeStore = useHomeStore();
const { isUserPos: preferUserPos } = storeToRefs(homeStore);

const emits = defineEmits<TPositionEmits>();

const isInit = ref<boolean>(false);
const isRefreshing = ref<boolean>(false);
const isUserPos = computed<boolean>({
  get: () => hasGameAccount.value && preferUserPos.value,
  set: (value: boolean) => {
    preferUserPos.value = value;
  },
});
const showMaterial = ref<boolean>(false);
const showCalendar = ref<boolean>(false);
const rewardIndex = ref<number>(0);
const curMaterial = shallowRef<MaterialInfo>(genEmptyMaterial(WikiMaterialData[0]));
const curItemC = shallowRef<TGApp.App.Calendar.Item>(AppCalendarData[0]);
const rewardList = shallowRef<Array<TGApp.Game.ActCalendar.ActReward>>([]);
const obsPos = shallowRef<Array<TGApp.BBS.Obc.PositionItem>>([]);
const userPos = shallowRef<Array<TGApp.Game.ActCalendar.ActItem>>([]);
const canSwitchPrev = computed<boolean>(() => findOpenableRewardIndex(rewardIndex.value, -1) >= 0);
const canSwitchNext = computed<boolean>(() => findOpenableRewardIndex(rewardIndex.value, 1) >= 0);
const canSwitchReward = computed<boolean>(
  () => rewardList.value.filter(canOpenRewardOverlay).length > 1,
);

watch(
  [isUserPos, () => account.value.uid, () => account.value.gameUid],
  async ([enabled, uid, gameUid], [wasEnabled, previousUid, previousGameUid]) => {
    const changed = uid !== previousUid || gameUid !== previousGameUid;
    if (changed) {
      userPos.value = [];
      homeStore.actCalendarData = undefined;
    }
    if (enabled) await loadUserPosition(changed);
    else if (wasEnabled) await loadWikiPosition();
  },
);

onMounted(async () => {
  try {
    if (isUserPos.value) await loadUserPosition();
    else await loadWikiPosition();
  } finally {
    emits("success");
    isInit.value = true;
  }
});

async function handleRefresh(): Promise<void> {
  isRefreshing.value = true;
  if (isUserPos.value) {
    userPos.value = [];
    homeStore.actCalendarData = undefined;
    await loadUserPosition(true);
  } else {
    obsPos.value = [];
    await loadWikiPosition();
  }
}

async function loadUserPosition(forceReload: boolean = false): Promise<void> {
  if (userPos.value.length > 0 && !forceReload) return;
  const ck = cookie.value;
  const role = account.value;
  if (!ck) {
    showSnackbar.warn("获取近期活动失败：未登录");
    return;
  }
  if (!hasGameAccount.value) return;
  if (isInit.value) await showLoading.start("正在获取近期活动");
  let data: TGApp.Game.ActCalendar.ActRes | undefined;
  try {
    if (homeStore.actCalendarData && !forceReload) {
      data = homeStore.actCalendarData;
    } else {
      const resp = await recordReq.actCalendar(ck, role);
      if (<number>resp.retcode === 1034) {
        await TGLogger.Warn("[PhCompPosition][loadUserPosition] 触发1034验证");
        if (!isInit.value || !isRefreshing.value) {
          if (isInit.value) await showLoading.end();
          isUserPos.value = false;
          if (isRefreshing.value) isRefreshing.value = false;
          await loadWikiPosition();
          return;
        }
        const challenge = await miscReq.challenge(getWebAccountCookies(ck));
        if (challenge === false) {
          if (isInit.value) {
            showSnackbar.error("极验验证失败，已切换至百科模式");
            await showLoading.end();
          }
          isUserPos.value = false;
          if (isRefreshing.value) isRefreshing.value = false;
          await loadWikiPosition();
          return;
        }
        const resp2 = await recordReq.actCalendar(ck, role, challenge);
        if (resp2.retcode !== 0) {
          if (isInit.value) {
            showSnackbar.warn(`[${resp2.retcode}] ${resp2.message}`);
            await showLoading.end();
          }
          if (isRefreshing.value) isRefreshing.value = false;
          await TGLogger.Warn(
            `[PhCompPosition][loadUserPosition] ${resp2.retcode}-${resp2.message}`,
          );
          return;
        }
        data = resp2.data;
      } else if (resp.retcode !== 0) {
        if (isInit.value) {
          showSnackbar.warn(`[${resp.retcode}] ${resp.message}`);
          await showLoading.end();
        }
        if (isRefreshing.value) isRefreshing.value = false;
        await TGLogger.Warn("[PhCompPosition][loadUserPosition] 获取近期活动异常");
        await TGLogger.Warn(`[PhCompPosition][loadUserPosition] ${resp.retcode}-${resp.message}`);
        return;
      } else {
        data = resp.data;
      }
      if (role.uid !== account.value.uid || role.gameUid !== account.value.gameUid) {
        isRefreshing.value = false;
        if (isInit.value) await showLoading.end();
        return;
      }
      homeStore.actCalendarData = data;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    if (isInit.value) {
      showSnackbar.error(`获取近期活动失败：${errMsg}`);
      await showLoading.end();
    }
    if (isRefreshing.value) isRefreshing.value = false;
    await TGLogger.Error("[PhCompPosition][loadUserPosition] 获取近期活动异常");
    await TGLogger.Error(`[PhCompPosition][loadUserPosition] ${e}`);
    return;
  }
  // 处理近期活动数据
  userPos.value = [...data.act_list, ...data.fixed_act_list]
    .filter((i) => i.start_timestamp !== "0")
    .sort((a, b) => Number(a.is_finished) - Number(b.is_finished) || b.id - a.id);
  if (isInit.value) await showLoading.end();
  if (isRefreshing.value) {
    showSnackbar.success("近期活动数据已刷新");
    isRefreshing.value = false;
  }
}

async function loadWikiPosition(): Promise<void> {
  if (obsPos.value.length > 0) return;
  if (isInit.value) await showLoading.start("正在加载近期活动");
  let resp: TGApp.BBS.Obc.PositionResp | undefined;
  try {
    resp = await takumiReq.obc.position();
    if (resp.retcode !== 0) {
      if (isInit.value) {
        showSnackbar.warn(`[${resp.retcode}] ${resp.message}`);
        await showLoading.end();
      }
      await TGLogger.Warn("[PhCompPosition][loadWikiPosition] 获取近期活动异常");
      await TGLogger.Warn(`[PhCompPosition][loadWikiPosition] ${resp.retcode}-${resp.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    if (isInit.value) {
      showSnackbar.error(`获取近期活动失败：${errMsg}`);
      await showLoading.end();
    }
    await TGLogger.Error("[PhCompPosition][loadWikiPosition] 获取近期活动异常");
    await TGLogger.Error(`[PhCompPosition][loadWikiPosition] ${e}`);
    return;
  }
  if (!resp) {
    if (isInit.value) await showLoading.end();
    return;
  }
  const dfsRes = dfsObc(resp.data.list);
  obsPos.value = dfsRes;
  if (dfsRes.length === 0) showSnackbar.warn("暂无近期活动");
  if (isInit.value) await showLoading.end();
  if (isRefreshing.value) {
    showSnackbar.success("近期活动数据已刷新");
    isRefreshing.value = false;
  }
}

function dfsObc(
  list: Array<TGApp.BBS.Obc.ObcItem<TGApp.BBS.Obc.PositionItem>>,
): Array<TGApp.BBS.Obc.PositionItem> {
  const res: Array<TGApp.BBS.Obc.PositionItem> = [];
  for (const item of list) {
    if (item.name === "近期活动") res.push(...item.list);
    if (item.children) res.push(...dfsObc(item.children));
  }
  return res;
}

function genEmptyMaterial(material: TGApp.App.Material.WikiItem): MaterialInfo {
  return {
    info: material,
    tb: {
      uid: Number(account.value.gameUid),
      id: material.id,
      count: 0,
      updated: fmtUtil.dateTime(Date.now()),
    },
  };
}

async function loadMaterial(material: TGApp.App.Material.WikiItem): Promise<MaterialInfo> {
  const dbGet = await TSUserBagMaterial.getMaterial(Number(account.value.gameUid), material.id);
  let res: MaterialInfo = genEmptyMaterial(material);
  if (dbGet.length > 0) res.tb = dbGet[0];
  return res;
}

function canOpenRewardOverlay(reward: TGApp.Game.ActCalendar.ActReward): boolean {
  return (
    WikiMaterialData.some((item) => item.id === reward.item_id) ||
    AppCalendarData.some((item) => item.id === reward.item_id)
  );
}

/**
 * 从当前位置沿方向查找下一个可打开浮窗的奖励
 * @param fromIndex - 当前索引
 * @param step - 方向，1 下一个 / -1 上一个
 */
function findOpenableRewardIndex(fromIndex: number, step: 1 | -1): number {
  let index = fromIndex + step;
  while (index >= 0 && index < rewardList.value.length) {
    const reward = rewardList.value[index];
    if (reward !== undefined && canOpenRewardOverlay(reward)) return index;
    index += step;
  }
  return -1;
}

async function openRewardOverlay(cur: TGApp.Game.ActCalendar.ActReward): Promise<boolean> {
  const findM = WikiMaterialData.find((item) => item.id === cur.item_id);
  if (findM) {
    showCalendar.value = false;
    curMaterial.value = await loadMaterial(findM);
    showMaterial.value = true;
    return true;
  }
  const findC = AppCalendarData.find((item) => item.id === cur.item_id);
  if (findC) {
    showMaterial.value = false;
    curItemC.value = findC;
    showCalendar.value = true;
    return true;
  }
  return false;
}

async function handleMaterial(
  cur: TGApp.Game.ActCalendar.ActReward,
  list: Array<TGApp.Game.ActCalendar.ActReward>,
): Promise<void> {
  rewardList.value = list;
  const currentIndex = list.findIndex((item) => item.item_id === cur.item_id);
  rewardIndex.value = currentIndex >= 0 ? currentIndex : 0;
  const opened = await openRewardOverlay(cur);
  if (opened) return;
  if (cur.wiki_url === "") {
    showSnackbar.warn("未检测到跳转链接");
    return;
  }
  await openUrl(cur.wiki_url);
}

async function switchReward(isNext: boolean): Promise<void> {
  const nextIndex = findOpenableRewardIndex(rewardIndex.value, isNext ? 1 : -1);
  if (nextIndex < 0) {
    showSnackbar.warn(isNext ? "已经是最后一个奖励了" : "已经是第一个奖励了");
    return;
  }
  const reward = rewardList.value[nextIndex];
  if (reward === undefined) return;
  rewardIndex.value = nextIndex;
  await openRewardOverlay(reward);
}
</script>
<style lang="scss" scoped>
.tp-refresh {
  cursor: pointer;

  &:hover {
    opacity: 0.8;
  }
}

.tp-switch {
  display: flex;
  height: 36px;
  align-items: center;
  justify-content: center;
  margin-right: 4px;
}

.tp-grid {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(auto-fill, minmax(calc(400px), 0.5fr));
}

.tp-reward-arrow {
  width: 40px;
  height: 40px;
  flex-shrink: 0;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  background: var(--box-bg-1);
  color: var(--box-text-2);
}
</style>
