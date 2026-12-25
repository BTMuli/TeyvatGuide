<!-- 原粹树脂显示组件 -->
<template>
  <div :class="{ 'ph-dnr-max': full }" class="ph-dnr-box">
    <div class="pdb-resin-icon">
      <img alt="原粹树脂" src="/UI/daily/resin.webp" />
    </div>
    <div class="pdb-resin-info">
      <div class="pdb-resin-title">
        <span>原粹树脂</span>
        <span>{{ current }}/{{ max }}</span>
      </div>
      <div class="pdb-resin-desc">
        <Transition mode="out-in" name="dn-flip">
          <button
            v-if="!showCountdown && fullTimeText"
            key="fulltime"
            :title="'点击查看倒计时'"
            aria-label="切换为倒计时显示"
            class="pdb-resin-fulltime clickable tg-text-button"
            type="button"
            @click="showCountdown = true"
          >
            {{ fullTimeText }}回满
          </button>
          <button
            v-else
            key="countdown"
            :aria-label="fullTimeText ? '切换为回满时间显示' : undefined"
            :disabled="!fullTimeText"
            :title="fullTimeText ? `${fullTimeText}回满` : ''"
            class="pdb-resin-countdown clickable tg-text-button"
            type="button"
            @click="showCountdown = false"
          >
            {{ formattedTime }}
          </button>
        </Transition>
      </div>
    </div>
  </div>
</template>
<script lang="ts" setup>
import fmtUtil from "@utils/display/fmtUtil.js";
import { computed, onMounted, onUnmounted, ref, watch } from "vue";

type PhDailyNoteResinProps = {
  currentResin: number;
  maxResin: number;
  recoveryTime: string;
};

const props = defineProps<PhDailyNoteResinProps>();

const remainedTime = ref<number>(0);
const initialCurrent = ref<number>(0);
const fullTimeText = ref<string>("");
const showCountdown = ref<boolean>(false);

const max = computed<number>(() => props.maxResin ?? 200);
const current = computed<number>(() => {
  const totalToRecover = max.value - initialCurrent.value;
  if (totalToRecover <= 0) return max.value;
  if (remainedTime.value <= 0) return max.value;
  const recovered = Math.floor(totalToRecover - remainedTime.value / 480);
  return Math.min(initialCurrent.value + Math.max(recovered, 0), max.value);
});
const full = computed<boolean>(() => current.value === max.value);
const formattedTime = computed<string>(() => {
  if (remainedTime.value <= 0) return "已恢复满";
  return fmtUtil.remainingTime(remainedTime.value * 1000);
});

let timer: ReturnType<typeof setInterval> | null = null;

onMounted(() => {
  initTime();
  startTimer();
});

onUnmounted(() => {
  stopTimer();
});

watch(
  () => props.recoveryTime,
  () => {
    initTime();
    stopTimer();
    startTimer();
  },
);

function initTime(): void {
  initialCurrent.value = props.currentResin || 0;
  const time = props.recoveryTime;
  remainedTime.value = typeof time === "string" ? parseInt(time) : time || 0;
  fullTimeText.value = fmtUtil.fullTime(remainedTime.value);
}

function startTimer(): void {
  if (remainedTime.value <= 0) return;
  timer = setInterval(() => {
    if (remainedTime.value > 0) {
      remainedTime.value -= 1;
      if (remainedTime.value <= 0) {
        fullTimeText.value = "";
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
</script>
<style lang="scss" scoped>
.ph-dnr-box {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  padding: 4px;
  border-radius: 4px;
  background: var(--box-bg-2);
  gap: 4px;

  &.ph-dnr-max {
    background: linear-gradient(135deg, var(--tgc-od-red) 0%, var(--box-bg-2) 80%);
  }
}

.pdb-resin-icon {
  position: relative;
  overflow: hidden;
  width: 28px;
  height: 28px;
  flex-shrink: 0;
  border-radius: 4px;

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
}

.pdb-resin-info {
  position: relative;
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
}

.pdb-resin-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-family: var(--font-title);
  font-size: 13px;
  font-weight: normal;
  white-space: nowrap;
}

.pdb-resin-desc {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--box-text-2);
  font-size: 10px;
  line-height: 1.2;
  white-space: nowrap;

  .clickable {
    overflow: hidden;
    max-width: 100%;
    padding: 0;
    border: none;
    border-radius: 2px;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font: inherit;
    line-height: 1.2;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;

    &:disabled {
      cursor: default;
    }

    &:focus-visible {
      outline: 2px solid var(--common-focus-ring);
      outline-offset: 1px;
    }

    &:hover:not(:disabled) {
      text-decoration: underline;
    }
  }

  .pdb-resin-fulltime {
    color: var(--tgc-od-orange);
    font-weight: 600;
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
