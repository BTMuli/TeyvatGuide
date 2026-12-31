<!-- 近期活动卡片组件（用户）-->
<template>
  <div ref="posRef" class="ph-pos-user-card">
    <div class="ph-puc-content">
      <div class="ph-puc-top">
        <div class="title">
          <v-icon v-if="isFin" color="var(--tgc-od-green)" title="已完成">
            mdi-checkbox-marked-circle-outline
          </v-icon>
          <v-icon v-else color="var(--tgc-od-white)" title="未完成">mdi-circle</v-icon>
          <span>{{ props.pos.name }}</span>
          <button
            aria-label="分享活动"
            class="share tg-icon-button"
            data-html2canvas-ignore
            title="分享活动"
            type="button"
            @click.stop="sharePos()"
          >
            <v-icon aria-hidden="true" size="12">mdi-share-variant</v-icon>
          </button>
        </div>
        <div class="subtitle">
          <!-- 处理幽境危战 -->
          <template v-if="props.pos.type === gameEnum.actCalendar.actType.HardChallenge">
            <button
              aria-label="前往幽境页面"
              class="challenge-append"
              title="点击前往幽境页面"
              type="button"
              @click="toChallenge()"
            >
              <template v-if="!props.pos.hard_challenge_detail.is_unlock">
                <span>未解锁</span>
              </template>
              <template v-else>
                <span>最佳记录</span>
                <span>{{ props.pos.hard_challenge_detail.second }}s</span>
                <img
                  :src="`/icon/challenge/UI_LeyLineChallenge_Medal_${props.pos.hard_challenge_detail.difficulty}.webp`"
                  :title="gameEnum.challenge.diffDesc(props.pos.hard_challenge_detail.difficulty)"
                  alt="medal"
                />
                <span
                  v-if="props.pos.hard_challenge_detail.sub.seconds > 0"
                  :title="`紊乱爆发期结束:${endHd}`"
                  class="challenge-sub"
                >
                  <span>{{ props.pos.hard_challenge_detail.sub.x }}</span>
                  <span>/{{ props.pos.hard_challenge_detail.sub.y }}</span>
                  <img alt="sub" src="/icon/challenge/pos_sub.webp" />
                </span>
              </template>
            </button>
          </template>
          <!-- 处理真境剧诗 -->
          <template v-else-if="props.pos.type === gameEnum.actCalendar.actType.RoleCombat">
            <button
              aria-label="前往剧诗页面"
              class="combat-append"
              title="点击前往剧诗页面"
              type="button"
              @click="toCombat()"
            >
              <span>{{ getCombatStat(props.pos.role_combat_detail) }}</span>
            </button>
          </template>
          <!-- 处理深境螺旋 -->
          <template v-else-if="props.pos.type === gameEnum.actCalendar.actType.Tower">
            <button
              aria-label="前往深渊页面"
              class="abyss-append"
              title="点击前往深渊页面"
              type="button"
              @click="toAbyss()"
            >
              <template v-if="!props.pos.tower_detail.is_unlock">
                <span>未解锁</span>
              </template>
              <template v-else-if="!props.pos.tower_detail.has_data">
                <span>尚未挑战</span>
              </template>
              <template v-else>
                <span>
                  {{ props.pos.tower_detail.max_star }}/{{ props.pos.tower_detail.total_star }}
                </span>
                <img alt="abyss" src="/icon/star/Abyss.webp" />
              </template>
            </button>
          </template>
          <!-- 处理区域探索 -->
          <template v-else-if="props.pos.type === gameEnum.actCalendar.actType.Explore">
            <span>当前区域探索度: {{ props.pos.explore_detail.explore_percent }}%</span>
          </template>
          <!-- 处理双倍经验 -->
          <template v-else-if="props.pos.type === gameEnum.actCalendar.actType.Double">
            <span>
              剩余双倍次数: {{ props.pos.double_detail.left }}/{{ props.pos.double_detail.total }}
            </span>
          </template>
          <!-- 处理立本活动 -->
          <template v-else-if="props.pos.type === gameEnum.actCalendar.actType.LiBen">
            <span>当天{{ props.pos.liben_detail.status === 1 ? "未" : "已" }}兑换</span>
            <span>{{ props.pos.liben_detail.progress }}/{{ props.pos.liben_detail.total }}</span>
            <span>
              {{ props.pos.liben_detail.is_has_taken_special_reward ? "已" : "未" }}领取礼盒
            </span>
          </template>
          <!-- 处理累登活动 -->
          <template v-else-if="props.pos.type === gameEnum.actCalendar.actType.SignIn">
            <span>
              {{ props.pos.sign_in_detail.progress }}/{{ props.pos.sign_in_detail.total }}
            </span>
            <span>当天{{ props.pos.sign_in_detail.status === 1 ? "未领取" : "已领取" }}</span>
          </template>
        </div>
      </div>
      <div class="ph-puc-duration">
        <template v-if="isStart">
          <span data-html2canvas-ignore title="剩余时间">
            {{ fmtUtil.remainingTime(restTs * 1000) }}
          </span>
          <span title="活动时间">
            {{ fmtUtil.dateTime(Number(props.pos.start_timestamp) * 1000) }} ~
            {{ fmtUtil.dateTime(Number(props.pos.end_timestamp) * 1000) }}
          </span>
        </template>
        <template v-else>
          <span>未开始</span>
        </template>
      </div>
      <div class="ph-puc-desc" v-html="parseHtmlText(props.pos.desc)" />
      <div class="ph-puc-rewards">
        <div
          v-for="reward in props.pos.reward_list"
          :key="reward.item_id"
          :title="`${reward.name}${reward.num > 0 ? `x${fmtUtil.num(reward.num)}` : ''}`"
          class="ph-puc-reward"
          @click="showMaterial(reward)"
        >
          <img :src="`/icon/bg/${reward.rarity}-Star.webp`" alt="bg" class="bg" />
          <img :alt="reward.name" :src="reward.icon" class="icon" />
          <span v-if="reward.num > 0" class="count">{{ fmtUtil.num(reward.num) }}</span>
        </div>
      </div>
    </div>
    <v-progress-linear
      :reverse="true"
      v-if="isStart"
      :rounded="true"
      :model-value="percent"
      class="ph-puc-progress"
      color="var(--tgc-od-green)"
    />
  </div>
</template>
<script lang="ts" setup>
import showLoading from "@comp/func/loading.js";
import gameEnum from "@enum/game.js";
import { parseHtmlText } from "@utils/common/toolFunc.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { generateShareImg } from "@utils/share/TGShare.js";
import { computed, onMounted, onUnmounted, ref, useTemplateRef } from "vue";
import { useRouter } from "vue-router";

type PhCompPositionUserProps = { pos: TGApp.Game.ActCalendar.ActItem };
type PhCompPositionUserEmits = {
  clickM: [cur: TGApp.Game.ActCalendar.ActReward, list: Array<TGApp.Game.ActCalendar.ActReward>];
};

// eslint-disable-next-line no-undef
let timer: NodeJS.Timeout | null = null;
const router = useRouter();

const props = defineProps<PhCompPositionUserProps>();
const emits = defineEmits<PhCompPositionUserEmits>();
const posEl = useTemplateRef<HTMLDivElement>("posRef");

const endTs = ref<number>(0);
const restTs = ref<number>(0);
const durationTs = ref<number>(0);
const endHd = ref<string>();
const isStart = computed<boolean>(() => {
  return props.pos.start_timestamp !== "0";
});
const isFin = computed<boolean>(() => {
  if (props.pos.type === gameEnum.actCalendar.actType.LiBen) {
    return props.pos.liben_detail.is_has_taken_special_reward;
  }
  return props.pos.is_finished;
});
const percent = computed<number>(() => {
  if (durationTs.value <= 0) return 0;
  if (restTs.value > durationTs.value) return 100;
  return (restTs.value * 100) / durationTs.value;
});

onMounted(() => {
  endTs.value = Number(props.pos.end_timestamp);
  restTs.value = props.pos.countdown_seconds || 0;
  if (restTs.value > 0) {
    durationTs.value = endTs.value - Number(props.pos.start_timestamp);
  }
  if (timer !== null) clearInterval(timer);
  timer = setInterval(handlePosition, 1000);
  if (
    props.pos.type === "ActTypeHardChallenge" &&
    props.pos.hard_challenge_detail.sub.seconds >= 0
  ) {
    endHd.value = fmtUtil.dateTime(Date.now() + props.pos.hard_challenge_detail.sub.seconds * 1000);
  }
});

onUnmounted(() => {
  if (timer !== null) clearInterval(timer);
});

function handlePosition(): void {
  if (restTs.value < 1) {
    if (timer !== null) clearInterval(timer);
    timer = null;
    restTs.value = 0;
    return;
  }
  restTs.value = endTs.value - Math.floor(Date.now() / 1000);
}

async function toChallenge(): Promise<void> {
  await router.push({ name: "幽境危战" });
}

async function toCombat(): Promise<void> {
  await router.push({ name: "真境剧诗" });
}

async function toAbyss(): Promise<void> {
  await router.push({ name: "深境螺旋" });
}

function showMaterial(reward: TGApp.Game.ActCalendar.ActReward): void {
  emits("clickM", reward, props.pos.reward_list);
}

function getCombatStat(detail: TGApp.Game.ActCalendar.ActRoleCombat): string {
  if (!detail.is_unlock) return "未解锁";
  if (!detail.has_data) return "尚未挑战";
  if (detail.difficulty_id < 5) return `第${detail.max_round_id}幕`;
  return `月谕模式·第${detail.max_round_id}幕·圣牌${detail.tarot_finished_cnt}`;
}

async function sharePos(): Promise<void> {
  const el = posEl.value;
  if (!el) return;
  const fileName = `活动-${props.pos.name}`;
  await showLoading.start("正在生成分享图片", fileName);
  try {
    // 只取消克隆卡片的等高拉伸，避免截图时改变首页布局。
    await generateShareImg(fileName, el, 2.5, false, (cloned) => {
      cloned.classList.add("is-sharing");
    });
  } finally {
    await showLoading.end();
  }
}
</script>
<style lang="scss" scoped>
@media (prefers-reduced-motion: reduce) {
  .ph-puc-reward .icon {
    transition: none;
  }

  .ph-puc-reward:hover .icon {
    transform: none;
  }
}

.ph-pos-user-card {
  position: relative;
  display: flex;
  height: 100%;
  box-sizing: border-box;
  flex-direction: column;
  align-items: flex-start;
  justify-content: flex-start;
  padding: 8px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-1);
  color: var(--box-text-1);
  row-gap: 4px;
}

.ph-pos-user-card.is-sharing {
  height: auto;
  align-self: start;
}

.ph-puc-content {
  display: flex;
  width: 100%;
  flex: 1 0 auto;
  flex-direction: column;
  align-items: flex-start;
  row-gap: 4px;
}

.ph-puc-top {
  position: relative;
  display: flex;
  width: 100%;
  align-items: flex-end;
  justify-content: space-between;
  column-gap: 8px;

  .title {
    position: relative;
    display: flex;
    min-width: 0;
    align-items: center;
    justify-content: flex-start;
    column-gap: 4px;
    font-family: var(--font-title);
    font-weight: normal;
    white-space: nowrap;

    .share {
      display: inline-flex;
      flex-shrink: 0;
      align-items: center;
      justify-content: center;
      padding: 2px;
      border: none;
      border-radius: 4px;
      background: transparent;
      color: var(--box-text-4);
      cursor: pointer;

      &:hover {
        color: var(--tgc-yellow-2);
      }

      &:focus-visible {
        outline: 2px solid var(--common-focus-ring);
        outline-offset: 2px;
      }
    }
  }

  .subtitle {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    column-gap: 4px;
    font-size: 12px;
    white-space: nowrap;

    .challenge-append,
    .combat-append,
    .abyss-append {
      display: flex;
      align-items: center;
      justify-content: flex-start;
      padding: 2px 4px;
      border: none;
      border-radius: 4px;
      background: transparent;
      color: inherit;
      column-gap: 4px;
      cursor: pointer;
      font: inherit;
      user-select: none;

      &:focus-visible {
        outline: 2px solid var(--common-focus-ring);
        outline-offset: 2px;
      }
    }

    .challenge-append img,
    .abyss-append img {
      width: 24px;
      height: 24px;
      flex-shrink: 0;
      cursor: pointer;
    }

    .abyss-append img {
      filter: var(--icon-filter);
    }

    .challenge-sub {
      position: relative;
      display: flex;
      align-items: center;
    }
  }
}

.ph-puc-duration {
  display: flex;
  align-items: flex-end;
  justify-content: flex-start;
  color: var(--box-text-2);
  column-gap: 4px;
  font-size: 12px;
  user-select: none;
  white-space: nowrap;

  span:last-child {
    font-size: 10px;
    opacity: 0.6;
  }
}

.ph-puc-desc {
  font-size: 12px;
  opacity: 0.8;
}

.ph-puc-rewards {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-start;
  gap: 8px;
}

.ph-puc-reward {
  position: relative;
  display: flex;
  overflow: hidden;
  width: 48px;
  height: 48px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--common-shadow-2);
  border-radius: 4px;
  background: var(--box-bg-2);
  cursor: pointer;

  .bg {
    position: absolute;
    z-index: 0;
    top: 0;
    left: 0;
    width: 100%;
    height: 100%;
  }

  .icon {
    position: relative;
    z-index: 1;
    width: 40px;
    height: 40px;
    transition: transform var(--motion-duration-fast) var(--motion-ease-standard);
  }

  .count {
    position: absolute;
    z-index: 2;
    bottom: 0;
    left: 0;
    width: 100%;
    box-sizing: border-box;
    -webkit-backdrop-filter: blur(4px);
    backdrop-filter: blur(4px);
    background: #00000080;
    color: var(--tgc-white-1);
    font-family: var(--font-title);
    font-size: 10px;
    font-weight: normal;
    text-align: center;
  }

  &:hover .icon {
    transform: scale(1.1);
  }
}

.ph-puc-progress {
  position: relative;
}
</style>
