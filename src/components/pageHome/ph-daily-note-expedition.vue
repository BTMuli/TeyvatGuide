<!-- 探索派遣单项 -->
<template>
  <div :class="{ empty: expedition.status === dnEnum.expedition.EMPTY }" class="dni-exp-item">
    <div class="dni-exp-icon">
      <img :src="expedition.avatar_side_icon" alt="角色" />
    </div>
    <div class="dni-exp-info">
      <div v-if="expedition.status === dnEnum.expedition.FINISHED" class="dni-exp-status finished">
        已完成
      </div>
      <div v-else-if="expedition.status === dnEnum.expedition.ONGOING" class="dni-exp-info-content">
        <div class="dni-exp-status">派遣中</div>
        <Transition mode="out-in" name="dn-flip">
          <button
            v-if="!showCountdown && fullTimeText"
            key="fulltime"
            :title="'点击查看倒计时'"
            aria-label="切换为倒计时显示"
            class="dni-exp-time clickable tg-text-button"
            type="button"
            @click="showCountdown = true"
          >
            {{ fullTimeText }}完成
          </button>
          <button
            v-else-if="showCountdown"
            key="countdown"
            :title="fullTimeText ? `${fullTimeText}完成` : ''"
            aria-label="切换为完成时间显示"
            class="dni-exp-time clickable tg-text-button"
            type="button"
            @click="showCountdown = false"
          >
            {{ formattedTime }}
          </button>
        </Transition>
      </div>
      <div v-else class="dni-exp-status empty">未派遣</div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import dnEnum from "@enum/dailyNote.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { onMounted, onUnmounted, ref, watch } from "vue";

type PhDailyNoteExpeditionProps = {
  expedition: TGApp.Game.DailyNote.Expedition;
};

const props = defineProps<PhDailyNoteExpeditionProps>();

const remainedTime = ref<number>(0);
const isFinished = ref<boolean>(false);
const formattedTime = ref<string>("");
const fullTimeText = ref<string>("");
const showCountdown = ref<boolean>(true);

let timer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  initTime();
  startTimer();
});

onUnmounted(() => {
  stopTimer();
});

watch(
  () => props.expedition.remained_time,
  () => {
    initTime();
    stopTimer();
    startTimer();
  },
);

function initTime(): void {
  const time = props.expedition.remained_time;
  remainedTime.value = typeof time === "string" ? parseInt(time) : time;
  isFinished.value =
    props.expedition.status === dnEnum.expedition.FINISHED || remainedTime.value <= 0;
  fullTimeText.value = fmtUtil.fullTime(remainedTime.value);
  updateFormattedTime();
}

function startTimer(): void {
  if (isFinished.value) return;

  timer = setInterval(() => {
    if (remainedTime.value > 0) {
      remainedTime.value -= 1;
      updateFormattedTime();

      if (remainedTime.value <= 0) {
        isFinished.value = true;
        stopTimer();
      }
    }
  }, 1000);
}

function stopTimer(): void {
  if (timer) {
    clearInterval(timer);
    timer = null;
  }
}

function updateFormattedTime(): void {
  if (remainedTime.value <= 0) {
    formattedTime.value = "0 小时 0 分钟 0 秒";
    return;
  }

  formattedTime.value = fmtUtil.remainingTime(remainedTime.value * 1000);
}
</script>
<style lang="scss" scoped>
.dni-exp-item {
  position: relative;
  display: flex;
  width: fit-content;
  height: 32px;
  align-items: center;
  justify-content: flex-start;
  padding-right: 14px;
  border-radius: 20px;
  background: linear-gradient(to right, var(--box-bg-2) 32px, var(--box-bg-1) 100%);

  &.empty {
    background: var(--box-bg-2);
    opacity: 0.5;
  }
}

.dni-exp-icon {
  position: relative;
  z-index: 1;
  width: 32px;
  height: 32px;
  border-radius: 50%;
  background: transparent;

  img {
    position: absolute;
    bottom: 6px;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
}

.dni-exp-info {
  position: relative;
  display: flex;
  align-items: center;
}

.dni-exp-info-content {
  position: relative;
  display: flex;
  flex-direction: column;
  line-height: 1;
}

.dni-exp-status {
  overflow: hidden;
  color: var(--tgc-od-orange);
  font-size: 10px;
  font-weight: bold;
  text-overflow: ellipsis;
  white-space: nowrap;

  &.finished {
    color: var(--tgc-od-green);
  }

  &.empty {
    color: var(--tgc-od-white);
  }
}

.dni-exp-time {
  overflow: hidden;
  color: var(--box-text-1);
  font-size: 10px;
  line-height: 1.2;
  text-overflow: ellipsis;
  white-space: nowrap;

  &.clickable {
    padding: 0;
    border: none;
    border-radius: 2px;
    background: transparent;
    cursor: pointer;
    font: inherit;
    text-align: left;

    &:focus-visible {
      outline: 2px solid var(--common-focus-ring);
      outline-offset: 1px;
    }

    &:hover {
      text-decoration: underline;
    }
  }
}

.dn-flip-enter-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-decelerate),
    transform var(--motion-duration-fast) var(--motion-ease-decelerate);
}

.dn-flip-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.dn-flip-enter-from,
.dn-flip-leave-to {
  opacity: 0;
  transform: translateY(2px);
}

@media (prefers-reduced-motion: reduce) {
  .dn-flip-enter-active,
  .dn-flip-leave-active {
    transition: none;
  }

  .dn-flip-enter-from,
  .dn-flip-leave-to {
    transform: none;
  }
}
</style>
