<template>
  <div class="tpu-box">
    <div class="tpu-top">
      <button
        v-if="props.copyable !== false"
        aria-label="复制 UID"
        class="tg-text-button"
        data-html2canvas-ignore
        type="button"
        @click="copyUid()"
      >
        <v-icon aria-hidden="true" size="12">mdi-content-copy</v-icon>
        <span>复制</span>
      </button>
      <span class="tpu-game">
        {{ props.data.insert.game_user_info.game_name || gameInfo?.name || "未知游戏" }}
      </span>
    </div>
    <div class="tpu-main">UID {{ props.data.insert.game_user_info.game_uid }}</div>
    <div class="tpu-sub">
      <span>{{ nickname }}</span>
      <span>|</span>
      <span>{{ props.data.insert.game_user_info.region_name }}</span>
      <span>|</span>
      <span>{{ props.data.insert.game_user_info.level }}级</span>
    </div>
  </div>
</template>
<script lang="ts" setup>
import showSnackbar from "@comp/func/snackbar.js";
import useAppStore from "@store/app.js";
import useBBSStore from "@store/bbs.js";
import { storeToRefs } from "pinia";
import { computed, ref, shallowRef, watch } from "vue";

type TpUidProps = { data: TGApp.BBS.GameUid.Node; copyable?: boolean };
type TpUidColors = Record<"background" | "uid" | "roleInfo" | "gameTag" | "gameTagStroke", string>;

const { gameUidCards, gameList } = storeToRefs(useBBSStore());
const { theme } = storeToRefs(useAppStore());

const defaultCard: TGApp.BBS.AppConfig.GameUidCardConf = {
  main_text_color: "#a17a58ff",
  is_open: true,
  background_color: "#ffffff",
  image_url: "/UI/post/tp_uid_bg.webp",
};

const props = defineProps<TpUidProps>();
const nickname = ref<string>("");
const gameInfo = shallowRef<TGApp.BBS.Game.Item>();
const cardInfo = shallowRef<TGApp.BBS.AppConfig.GameUidCardConf>(defaultCard);

const bgImage = computed<string>(() => `url('${cardInfo.value.image_url}')`);
const cardColors = computed<TpUidColors>(() => {
  const config = cardInfo.value.theme_v2?.[theme.value === "dark" ? "dark" : "light"];
  return {
    background: toCssColor(config?.card_background_color, "var(--common-shadow-1)"),
    uid: toCssColor(config?.uid_number_color, "var(--common-text-title)"),
    roleInfo: toCssColor(config?.role_info_text_color, "var(--box-text-2)"),
    gameTag: toCssColor(config?.game_tag_text_color, "var(--box-text-2)"),
    gameTagStroke: toCssColor(config?.game_tag_stroke_color, "var(--common-shadow-2)"),
  };
});

watch(
  [() => props.data.insert.game_user_info, gameList, gameUidCards],
  ([gameUserInfo]) => {
    try {
      nickname.value = decodeURIComponent(gameUserInfo.nickname);
    } catch {
      nickname.value = gameUserInfo.nickname;
    }
    gameInfo.value = getGameInfo(gameUserInfo);
    cardInfo.value = gameInfo.value
      ? (gameUidCards.value[gameInfo.value.id] ?? defaultCard)
      : defaultCard;
  },
  { immediate: true, deep: true },
);

/**
 * 将 APK 的 RGB/ARGB 颜色转换为 CSS RGBA，缺失或无效时使用主题语义色。
 * @since Beta v0.14.4
 */
function toCssColor(value: string | null | undefined, fallback: string): string {
  const hex = value?.trim().replace(/^#/, "");
  if (!hex || !/^(?:[\da-f]{6}|[\da-f]{8})$/i.test(hex)) return fallback;
  if (hex.length === 6) return `#${hex}ff`;
  return `#${hex.slice(2)}${hex.slice(0, 2)}`;
}

async function copyUid(): Promise<void> {
  await navigator.clipboard.writeText(props.data.insert.game_user_info.game_uid);
  showSnackbar.success("已复制UID");
}

function getGameInfo(info: TGApp.BBS.GameUid.Info): TGApp.BBS.Game.Item | undefined {
  const enName = info.game_biz.split("_")[0];
  if (!enName) return undefined;
  return gameList.value.find((g) => g.op_name === enName || g.en_name === enName);
}
</script>
<style lang="scss" scoped>
.tpu-box {
  position: relative;
  display: flex;
  max-width: 100%;
  box-sizing: border-box;
  flex-direction: column;
  align-items: flex-start;
  justify-content: center;
  padding: 4px 4px 8px;
  border-radius: 2px;
  background-color: v-bind("cardColors.background");
  background-image: v-bind(bgImage); /* stylelint-disable-line value-keyword-case */
  background-position: right bottom;
  background-repeat: no-repeat;
  background-size: contain;
  color: v-bind("cardColors.uid");
}

.tpu-top {
  display: flex;
  align-items: center;
  justify-content: center;
  margin-left: auto;
  column-gap: 4px;
  font-size: 12px;

  :first-child {
    cursor: pointer;
  }
}

.tpu-main {
  display: flex;
  align-items: center;
  justify-content: center;
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
}

.tpu-sub {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-start;
  color: v-bind("cardColors.roleInfo");
  column-gap: 2px;
  font-size: 12px;
}

.tpu-game {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0 2px;
  border: 1px solid v-bind("cardColors.gameTagStroke");
  border-radius: 2px;
  color: v-bind("cardColors.gameTag");
  font-size: 10px;
}
</style>
