<!-- 米游币任务 -->
<template>
  <div ref="tusmRef" class="tusm-box">
    <div class="tusm-top">
      <div class="tusm-title" title="点击生成分享" @click="genShare()">
        <span>米游币任务({{ todayPoints }}/{{ totalPoints }})</span>
        <button
          aria-label="相关记录"
          class="tg-icon-button"
          data-html2canvas-ignore
          title="相关记录"
          type="button"
          @click.stop="openRecord()"
        >
          <v-icon aria-hidden="true" color="var(--tgc-od-blue)" size="16">mdi-receipt-text</v-icon>
        </button>
        <button
          aria-label="相关公告"
          class="tg-icon-button"
          data-html2canvas-ignore
          title="相关公告"
          type="button"
          @click.stop="toInfoPost()"
        >
          <v-icon aria-hidden="true" color="var(--tgc-od-red)" size="16">mdi-bullhorn</v-icon>
        </button>
      </div>
      <div class="tusm-acts" data-html2canvas-ignore>
        <v-btn :loading="loadState" class="tusm-btn" @click="tryRefresh()">刷新</v-btn>
        <v-btn :loading="loadMission" class="tusm-btn" @click="tryAuto()">执行</v-btn>
      </div>
    </div>
    <div class="tusm-mid">
      <div class="tusm-total">
        <span>持有米游币：</span>
        <img alt="米游币" class="tusm-coin" src="/UI/app/miyou-coin.webp" />
        <span>{{ fmtUtil.num(userPoints) }}</span>
      </div>
    </div>
    <div class="tusm-content">
      <div v-for="mission in parseMissions" :key="mission.id" class="mission-item">
        <div class="left">
          <v-icon v-if="!mission.status" color="var(--tgc-od-white)">mdi-circle</v-icon>
          <v-icon v-else color="var(--tgc-od-green)">mdi-checkbox-marked-circle-outline</v-icon>
          <span class="mission-text">
            <span>{{ mission.name }} - {{ mission.reward }}</span>
            <img alt="米游币" src="/UI/app/miyou-coin.webp" />
          </span>
          <span v-if="mission.cycleTimes">- Day{{ mission.cycleTimes }}</span>
        </div>
        <div class="right">
          <span>
            <v-progress-linear
              :model-value="(mission.process / mission.total) * 100"
              color="var(--tgc-od-blue)"
              height="8"
              rounded
            />
          </span>
          <span>{{ mission.process }}/{{ mission.total }}</span>
        </div>
      </div>
    </div>
  </div>
  <TusMoRecord v-model="showRecord" :account="props.acCur" />
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import TusMoRecord from "@comp/userScripts/tus-mo-record.vue";
import apiHubReq from "@req/apiHubReq.js";
import miscReq from "@req/miscReq.js";
import { getCookieTokenCookie } from "@utils/account/accountCookie.js";
import TGNotify from "@utils/app/TGNotify.js";
import { createPost } from "@utils/app/TGWindow.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { maskUid, maskUidName } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import { generateShareImg } from "@utils/share/TGShare.js";
import TGLogger from "@utils/system/TGLogger.js";
import { ref, shallowRef, useTemplateRef, watch } from "vue";

/** 用于渲染的任务项 */
type ParseMission = {
  /** 任务ID */
  id: number;
  /** 任务Key */
  key: string;
  /** 任务名称 */
  name: string;
  /** 任务进度 */
  process: number;
  /** 任务总进度 */
  total: number;
  /** 是否完成任务 */
  status: boolean;
  /** 米游币奖励 */
  reward: number;
  /** 完成次数 */
  cycleTimes?: number;
};
/** 任务组件参数 */
type TusMissionProps = {
  /** 米社账号 */
  acCur: TGApp.App.Account.User | undefined;
};

const loadScript = defineModel<boolean>();
const props = defineProps<TusMissionProps>();

const todayPoints = ref<number>(0);
const totalPoints = ref<number>(0);
const userPoints = ref<number>(0);
const loadState = ref<boolean>(false);
const loadMission = ref<boolean>(false);
const parseMissions = shallowRef<Array<ParseMission>>([]);
const missionList = shallowRef<Array<TGApp.BBS.Mission.MissionItem>>([]);
const tusmEl = useTemplateRef<HTMLDivElement>("tusmRef");
const showRecord = ref<boolean>(false);

defineExpose({ tryAuto });

watch(
  () => props.acCur,
  () => {
    todayPoints.value = 0;
    totalPoints.value = 0;
    userPoints.value = 0;
    parseMissions.value = [];
    missionList.value = [];
  },
);

function mergeMission(
  list: Array<TGApp.BBS.Mission.MissionItem>,
  state: Array<TGApp.BBS.Mission.StateItem>,
): void {
  const res: Array<ParseMission> = [];
  for (const item of list) {
    const stateFind = state.find((i) => i.mission_id === item.id);
    if (!stateFind) {
      res.push({
        id: item.id,
        key: item.mission_key,
        name: item.name,
        process: 0,
        total: item.threshold,
        status: false,
        reward: item.points,
        cycleTimes: item.continuous_cycle_times === 0 ? undefined : item.continuous_cycle_times,
      });
      continue;
    }
    res.push({
      id: item.id,
      key: item.mission_key,
      name: item.name,
      total: item.threshold,
      process: stateFind.happened_times,
      status: stateFind.process === 1,
      reward: item.points,
      cycleTimes: item.continuous_cycle_times === 0 ? undefined : item.continuous_cycle_times,
    });
  }
  res.sort((a, b) => a.id - b.id);
  parseMissions.value = res;
}

async function tryRefresh(): Promise<void> {
  if (!props.acCur) {
    showSnackbar.warn("未检测到当前账号数据");
    return;
  }
  if (loadScript.value) {
    showSnackbar.warn("任务正在执行中，请稍后再试");
    return;
  }
  loadScript.value = true;
  loadState.value = true;
  await TGLogger.ScriptSep("米游币任务");
  await TGLogger.Script("[米游币任务]刷新任务状态");
  await refreshState(props.acCur.cookie);
  await TGLogger.ScriptSep("米游币任务", false);
  loadScript.value = false;
  loadState.value = false;
}

async function tryAuto(skip: boolean = false): Promise<void> {
  if (!props.acCur) {
    showSnackbar.warn("未检测到当前账号数据");
    return;
  }
  if (loadScript.value) {
    showSnackbar.warn("任务正在执行中，请稍后再试");
    return;
  }
  loadScript.value = true;
  loadMission.value = true;
  await TGLogger.ScriptSep("米游币任务");
  await TGLogger.Script("[米游币任务]开始执行任务");
  await refreshState(props.acCur.cookie);
  if (parseMissions.value.length === 0 || missionList.value.length === 0) {
    await TGLogger.ScriptSep("米游币任务", false);
    loadScript.value = false;
    loadMission.value = false;
    return;
  }
  await autoSign(props.acCur.cookie, skip);
  await TGLogger.Script("[米游币任务]任务执行完毕，即将刷新任务状态");
  await new Promise<void>((resolve) => setTimeout(resolve, 2000));
  await refreshState(props.acCur.cookie);
  await TGLogger.ScriptSep("米游币任务", false);
  loadScript.value = false;
  loadMission.value = false;
}

async function refreshState(ck: TGApp.App.Account.Cookie): Promise<void> {
  const ckState = getCookieTokenCookie(ck);
  await TGLogger.Script("[米游币任务]刷新任务状态");
  if (missionList.value.length === 0) {
    await TGLogger.Script("[米游币任务]未检测到任务列表，正在获取");
    try {
      const listResp = await apiHubReq.mission.list(ckState);
      console.log("米游币任务列表", listResp);
      if (listResp.retcode !== 0) {
        await TGLogger.Script(
          `[米游币任务]获取任务列表失败：${listResp.retcode} ${listResp.message}`,
          "warn",
        );
        showSnackbar.error(`[${listResp.retcode}] ${listResp.message}`);
        return;
      }
      missionList.value = [...listResp.data.missions, ...listResp.data.more_missions];
      await TGLogger.Script("[米游币任务]获取任务列表成功");
    } catch (e) {
      await TGLogger.Script(`[米游币任务]获取任务列表异常：${TGHttps.getErrMsg(e)}`, "error");
      return;
    }
  }
  await TGLogger.Script("[米游币任务]正在获取任务状态");
  try {
    const stateResp = await apiHubReq.mission.state(ckState);
    console.log("米游币任务状态", stateResp);
    if (stateResp.retcode !== 0) {
      await TGLogger.Script(
        `[米游币任务]获取任务状态失败：${stateResp.retcode} ${stateResp.message}`,
        "warn",
      );
      showSnackbar.error(`[${stateResp.retcode}] ${stateResp.message}`);
      return;
    }
    await TGLogger.Script("[米游币任务]获取任务状态成功");
    todayPoints.value = stateResp.data.already_received_points;
    totalPoints.value = stateResp.data.today_total_points;
    userPoints.value = stateResp.data.total_points;
    await TGLogger.Script("[米游币任务]合并任务数据");
    mergeMission(missionList.value, stateResp.data.states);
    await TGLogger.Script("[米游币任务]任务数据合并完成");
  } catch (e) {
    await TGLogger.Script(`[米游币任务]获取任务状态异常：${TGHttps.getErrMsg(e)}`, "error");
  }
}

async function autoSign(ck: TGApp.App.Account.Cookie, skip: boolean, ch?: string): Promise<void> {
  const signFind = parseMissions.value.find((i) => i.key === "continuous_sign");
  if (!signFind) {
    await TGLogger.Script("[米游币任务]未找到打卡任务");
    return;
  }
  if (signFind.status) {
    await TGLogger.Script("[米游币任务]今日已打卡");
    return;
  }
  await TGLogger.Script("[米游币任务]正在执行打卡");
  const ckSign = { stoken: ck.stoken, stuid: ck.stuid, mid: ck.mid };
  let resp: TGApp.BBS.Response.Base;
  try {
    resp = await apiHubReq.sign(ckSign, 2, ch);
  } catch (e) {
    await TGLogger.Script(`[米游币任务]打卡异常：${TGHttps.getErrMsg(e)}`, "error");
    return;
  }
  if (resp.retcode !== 0) {
    if (resp.retcode !== 1034) {
      await TGLogger.Script(`[米游币任务]打卡失败：${resp.retcode} ${resp.message}`);
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      return;
    }
    if (skip) {
      await TGLogger.Script("已设置跳过验证，打卡失败");
      await TGNotify.normal("自动打卡触发验证", `UID:${maskUid(ck.stuid)}`);
      return;
    }
    await TGLogger.Script(`[米游币任务]社区签到触发验证码，正在尝试验证`);
    const challenge = await miscReq.challenge(ckSign);
    if (challenge === false) {
      await TGLogger.Script(`[米游币任务]验证失败`);
      return;
    }
    await autoSign(ck, skip, challenge);
    return;
  }
  await TGLogger.Script("[米游币任务]打卡成功");
}

async function genShare(): Promise<void> {
  if (!tusmEl.value) return;
  await generateShareImg(`MiTasks_${maskUidName(props.acCur?.uid ?? "unknown")}`, tusmEl.value, 2);
}

async function toInfoPost(): Promise<void> {
  await createPost(74971515);
}

function openRecord(): void {
  showRecord.value = true;
}
</script>
<style lang="scss" scoped>
.tusm-box {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
}

.tusm-top,
.tusm-mid {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
}

.tusm-title {
  display: inline-flex;
  align-items: center;
  column-gap: 4px;
  cursor: pointer;
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
}

.tusm-total {
  position: relative;
  display: flex;
  align-items: center;
  column-gap: 4px;
}

.tusm-coin {
  position: relative;
  width: 16px;
  height: 16px;
  flex-shrink: 0;
  object-fit: contain;
}

.tusm-acts {
  display: flex;
  align-items: center;
  gap: 8px;
}

.tusm-switch-box {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  column-gap: 8px;
}

.tusm-switch {
  display: flex;
  height: 36px;
  align-items: center;
  justify-content: center;
  margin-right: 4px;
}

.tusm-btn {
  background: var(--tgc-btn-1);
  color: var(--btn-text);
}

.tusm-content {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.mission-item {
  position: relative;
  display: flex;
  width: 100%;
  box-sizing: border-box;
  align-items: center;
  justify-content: space-between;
  padding: 10px;
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-2);

  .left {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .right {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;

    :first-child {
      width: 100px;
    }
  }
}

.mission-text {
  display: inline-flex;
  align-items: center;
  column-gap: 2px;

  img {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
  }
}
</style>
