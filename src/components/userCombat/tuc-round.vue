<!-- 剧诗单幕 -->
<template>
  <div :id="props.anchorId" ref="tucrEl" class="tucr-box">
    <div class="tucr-top">
      <button aria-label="分享本幕战绩" class="tucr-title" type="button" @click="shareRound()">
        <img
          :class="`stat_${props.round.is_get_medal}`"
          :src="`/icon/combat/${getIcon()}.webp`"
          alt="combat"
        />
        <span class="tucr-label">
          {{
            isTarotRound()
              ? `圣牌挑战·${props.round.tarot_serial_no}`
              : `第${props.round.round_id}幕`
          }}
        </span>
      </button>
      <span class="tucr-time">{{ fmtUtil.dateTime(Number(props.round.finish_time) * 1000) }}</span>
    </div>
    <span v-if="showInfo" class="tucr-info">UID {{ maskUid(props.uid) }} | 第{{ props.id }}期</span>
    <TucAeBox :avatars="props.round.avatars" :enemies="props.round.enemies" />
    <div class="tucr-content">
      <TucBuffBox
        :class="props.round.choice_cards.length === 0 ? 'fill' : ''"
        :model-value="props.round.splendour_buff"
      />
      <TucCardBox :model-value="props.round.choice_cards" />
    </div>
  </div>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { maskUid } from "@utils/display/TGUid.js";
import TGShare from "@utils/share/TGShare.js";
import { nextTick, ref, useTemplateRef } from "vue";

import TucAeBox from "./tuc-ae-box.vue";
import TucBuffBox from "./tuc-buff-box.vue";
import TucCardBox from "./tuc-card-box.vue";

/**
 * 剧诗单幕的持久化记录展示参数。
 * @since Beta v0.14.2
 */
type TucRoundProps = {
  round: TGApp.Sqlite.Combat.Round;
  uid: string;
  id: number;
  anchorId?: string;
};
const props = defineProps<TucRoundProps>();
const showInfo = ref<boolean>(false);
const tucrRef = useTemplateRef<HTMLDivElement>("tucrEl");

function getIcon(): string {
  return `${isTarotRound() ? "tarot" : "star"}_${props.round.is_get_medal ? "1" : "0"}`;
}

function isTarotRound(): boolean {
  return props.round.is_tarot === true && props.round.tarot_serial_no !== undefined;
}

async function shareRound(): Promise<void> {
  if (!tucrRef.value) {
    showSnackbar.warn("未捕获到分享Dom");
    return;
  }
  showInfo.value = true;
  await nextTick();
  const fileName = `真境剧诗_第${props.round.round_id}幕`;
  try {
    await TGShare.canvas(fileName, tucrRef.value);
  } finally {
    showInfo.value = false;
  }
}
</script>
<style lang="scss" scoped>
.tucr-box {
  position: relative;
  display: flex;
  width: 100%;
  height: fit-content;
  flex-direction: column;
  align-items: center;
  padding: 12px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 8px;
  background: var(--box-bg-1);
  box-shadow: 0 2px 6px var(--common-shadow-1);
  row-gap: 12px;
}

.tucr-top {
  position: relative;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  padding: 0 0 8px;
  border: none;
  border-bottom: 1px solid var(--common-shadow-1);
  column-gap: 8px;
  text-align: left;
}

.tucr-title {
  position: relative;
  display: flex;
  width: fit-content;
  align-items: center;
  justify-content: flex-start;
  border: none;
  background: transparent;
  column-gap: 4px;
  cursor: pointer;
  text-align: left;

  img {
    height: 32px;
    flex-shrink: 0;
    object-fit: contain;

    &.stat_false {
      filter: invert(0.5);
    }
  }
}

.tucr-label {
  overflow: hidden;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tucr-time {
  flex-shrink: 0;
  margin-left: auto;
  font-size: 12px;
  opacity: 0.8;
  white-space: nowrap;
}

.tucr-info {
  position: absolute;
  z-index: -1;
  top: 24px;
  right: 8px;
  font-size: 12px;
  white-space: nowrap;
}

.tucr-content {
  position: relative;
  display: flex;
  width: 100%;
  max-width: 100%;
  align-items: stretch;
  justify-content: flex-start;
  column-gap: 12px;

  .fill {
    width: 100%;
  }
}
</style>
