<template>
  <div class="trc-box">
    <div class="trc-header">
      <div class="trc-title">
        <TMiImg class="trc-game-icon" :src="gameIcon" :ori="true" :size="24" alt="" />
        <slot name="title">
          <span>{{ config?.name }}兑换码</span>
        </slot>
      </div>
      <div class="trc-actions" data-html2canvas-ignore>
        <slot name="actions" :manual="isManual" />
        <v-btn
          v-if="liveCodes !== undefined && config"
          class="trc-action"
          type="button"
          :disabled="busy"
          :icon="isManual ? 'mdi-format-list-bulleted' : 'mdi-code-braces'"
          :title="isManual ? '返回直播兑换码' : '手动兑换'"
          :aria-label="isManual ? '返回直播兑换码' : '手动兑换'"
          :width="32"
          :height="32"
          rounded="lg"
          :variant="isManual ? 'tonal' : 'text'"
          @click="manualMode = !manualMode"
        />
        <v-btn
          class="trc-action"
          :disabled="!canRedeem || busy || !actionCodes.length"
          :loading="busy"
          :icon="isManual ? 'mdi-check' : 'mdi-gift-open-outline'"
          :title="busy ? '正在兑换，关闭窗口将停止后续请求' : isManual ? '确认兑换' : '一键兑换'"
          :aria-label="isManual ? '确认兑换' : '一键兑换'"
          :width="32"
          :height="32"
          rounded="lg"
          variant="tonal"
          @click="submit(actionCodes)"
        />
        <v-menu
          v-model="roleMenuOpen"
          :closeOnContentClick="false"
          location="bottom end"
          :offset="8"
        >
          <template #activator="{ props: menuProps }">
            <v-btn
              v-bind="menuProps"
              class="trc-action"
              icon="mdi-account-switch-outline"
              title="切换兑换角色"
              aria-label="切换兑换角色"
              :width="32"
              :height="32"
              rounded="lg"
              variant="tonal"
              :disabled="busy"
            />
          </template>
          <v-list class="trc-role-menu" density="compact" aria-label="选择兑换角色">
            <v-list-item
              v-for="role in roles"
              :key="role.gameUid"
              :active="role.gameUid === selectedUid"
              :disabled="!isRedeemRoleSupported(role)"
              class="trc-role-item"
              rounded="lg"
              @click="selectRole(role.gameUid)"
            >
              <v-list-item-title>{{ role.nickname }}</v-list-item-title>
              <v-list-item-subtitle>
                {{ maskUidTail(role.gameUid) }} · {{ role.regionName }}
              </v-list-item-subtitle>
              <template #append>
                <span
                  v-if="role.isOfficial !== 1"
                  class="trc-role-tag"
                  title="非官服角色无法兑换"
                  aria-label="非官服角色无法兑换"
                >
                  非官服
                </span>
                <v-icon
                  v-else-if="role.gameUid === selectedUid"
                  class="trc-role-check"
                  icon="mdi-check"
                  size="18"
                />
              </template>
            </v-list-item>
            <v-list-item v-if="!roles.length" class="trc-role-empty" title="当前账号没有绑定角色" />
          </v-list>
        </v-menu>
      </div>
    </div>
    <div v-if="selectedRole" class="trc-target">
      <v-icon icon="mdi-account-outline" size="16" />
      <span class="trc-nickname" :title="selectedRole.nickname">{{ selectedRole.nickname }}</span>
      <span class="trc-region">{{ selectedRole.regionName }}</span>
      <span class="trc-uid">{{ maskUid(selectedRole.gameUid) }}</span>
    </div>
    <p v-if="!canRedeem" class="trc-note">请先登录并绑定{{ config?.name }}官服角色</p>
    <div class="trc-mode-content" :class="{ 'trc-mode-manual': isManual }">
      <div
        v-if="liveCodes !== undefined"
        class="trc-mode-pane trc-live-pane"
        :aria-hidden="isManual"
        :inert="isManual"
      >
        <slot
          :submit="submit"
          :results="results"
          :busy="busy"
          :canRedeem="canRedeem"
          :currentCode="currentCode"
        />
      </div>
      <div
        v-if="config"
        class="trc-mode-pane trc-input"
        :aria-hidden="!isManual"
        :inert="!isManual"
        data-html2canvas-ignore
      >
        <v-textarea
          v-model="input"
          class="trc-textarea"
          :disabled="busy"
          label="兑换码"
          placeholder="输入或粘贴兑换码"
          density="compact"
          hideDetails
          noResize
          rows="2"
          variant="outlined"
        />
        <p class="trc-note">逗号、空格或换行分隔 · 自动去重 · 最多 20 个</p>
        <TRedeemProgress :codes :results :currentCode :busy />
      </div>
    </div>
    <p v-if="errorMessage" class="trc-error" role="alert">{{ errorMessage }}</p>
    <p v-if="resultTarget && resultTarget.gameUid !== selectedRole?.gameUid" class="trc-note">
      本次兑换角色：{{ resultTarget.nickname }}（{{ maskUid(resultTarget.gameUid) }}）
    </p>
  </div>
</template>
<script lang="ts" setup>
import redeemCode from "@req/redeemReq.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import useBBSStore from "@store/bbs.js";
import useUserStore from "@store/user.js";
import { maskUid, maskUidTail } from "@utils/display/TGUid.js";
import { parseRedeemCodes, redeemCodes } from "@utils/game/redeemCode.js";
import { getRedeemConfig, isRedeemRoleSupported } from "@utils/game/redeemConfig.js";
import { storeToRefs } from "pinia";
import { computed, onBeforeUnmount, ref, watch } from "vue";

import TMiImg from "./t-mi-img.vue";
import TRedeemProgress from "./t-redeem-progress.vue";

const { liveCodes, gid } = defineProps<{
  liveCodes?: Array<string>;
  gid: number;
}>();
defineSlots<{
  title?(): unknown;
  actions?(props: { manual: boolean }): unknown;
  default?(props: {
    submit: (selectedCodes: Array<string>) => Promise<void>;
    results: Array<TGApp.Game.Redeem.Result>;
    busy: boolean;
    canRedeem: boolean;
    currentCode: string;
  }): unknown;
}>();
const config = computed<TGApp.Game.Redeem.Config | undefined>(() => getRedeemConfig(gid));
const { gameList } = storeToRefs(useBBSStore());
const gameIcon = computed<string>(() => {
  const icon = gameList.value.find((game) => game.id === gid)?.app_icon;
  if (icon) return icon;
  if (gid === 1) return "/platforms/mhy/bh3.webp";
  if (gid === 2) return "/platforms/mhy/ys.webp";
  if (gid === 3) return "/platforms/mhy/bh2.webp";
  if (gid === 4) return "/platforms/mhy/wd.webp";
  if (gid === 6) return "/platforms/mhy/sr.webp";
  if (gid === 8) return "/platforms/mhy/zzz.webp";
  return "/platforms/mhy/mys.webp";
});
const roles = ref<Array<TGApp.Sqlite.Account.Game>>([]);
const selectedUid = ref<string>("");
const roleMenuOpen = ref<boolean>(false);
const selectedRole = computed(() => roles.value.find((role) => role.gameUid === selectedUid.value));
const { account, cookie, uid } = storeToRefs(useUserStore());
let active = true;
onBeforeUnmount(() => {
  active = false;
});
const manualMode = ref<boolean>(false);
const isManual = computed<boolean>(() => liveCodes === undefined || manualMode.value);
const input = ref<string>("");
const busy = ref<boolean>(false);
const currentCode = ref<string>("");
const errorMessage = ref<string>("");
const resultTarget = ref<TGApp.Sqlite.Account.Game>();
const results = ref<Array<TGApp.Game.Redeem.Result>>([]);
const codes = computed<Array<string>>(() => parseRedeemCodes(input.value));
const availableCodes = computed<Array<string>>(() => parseRedeemCodes((liveCodes ?? []).join(" ")));
const actionCodes = computed<Array<string>>(() =>
  isManual.value ? codes.value : availableCodes.value,
);
// 列表中的渠道服角色仅供查看，兑换入口始终要求选中官服角色。
const canRedeem = computed<boolean>(() => {
  const role = selectedRole.value;
  return Boolean(role && isRedeemRoleSupported(role) && cookie.value?.cookie_token_v2);
});
watch(
  [() => gid, uid],
  async (_, __, onCleanup) => {
    let cancelled = false;
    onCleanup(() => {
      cancelled = true;
    });
    roles.value = [];
    selectedUid.value = "";
    results.value = [];
    try {
      const bound = uid.value ? await TSUserAccount.game.getAccount(uid.value) : [];
      if (cancelled) return;
      // 当前游戏分区的绑定角色全部展示，官服标记只决定是否可选择。
      roles.value = bound.filter(matchesGame);
      const available = roles.value.filter(isRedeemRoleSupported);
      // 当前选中的是渠道服时，优先回退到可兑换的官服角色。
      const preferred = available.find((role) => role.gameUid === account.value.gameUid);
      selectedUid.value = (preferred ?? available[0])?.gameUid ?? "";
    } catch {
      if (!cancelled) errorMessage.value = "读取绑定角色失败，请重新打开后重试";
    }
  },
  { immediate: true },
);

/**
 * 切换兑换角色，拒绝渠道服角色及兑换进行中的切换。
 * @since Beta v0.14.2
 * @param gameUid - 待选择的游戏 UID
 */
function selectRole(gameUid: string): void {
  const role = roles.value.find((item) => item.gameUid === gameUid);
  if (busy.value || !role || !isRedeemRoleSupported(role)) return;
  selectedUid.value = gameUid;
  roleMenuOpen.value = false;
}

/**
 * 按当前社区分区对应的游戏筛选列表，不排除渠道服角色。
 * @since Beta v0.14.2
 * @param role - 绑定游戏角色
 * @returns 是否属于当前游戏
 */
function matchesGame(role: TGApp.Sqlite.Account.Game): boolean {
  const game = config.value;
  if (!game) return false;
  return role.gameBiz === game.biz;
}

async function submit(selectedCodes: Array<string>): Promise<void> {
  if (busy.value || !canRedeem.value || selectedCodes.length === 0) return;
  // 固定本次兑换的账号，避免切换账号影响进行中的批次。
  const target = selectedRole.value;
  if (!target || !cookie.value) return;
  const credential = { ...cookie.value };
  const batch = parseRedeemCodes(selectedCodes.join(" "));
  busy.value = true;
  errorMessage.value = "";
  const previous = resultTarget.value;
  const sameTarget =
    previous?.uid === target.uid &&
    previous.gameBiz === target.gameBiz &&
    previous.gameUid === target.gameUid;
  results.value = sameTarget ? results.value.filter((result) => !batch.includes(result.code)) : [];
  resultTarget.value = target;
  try {
    await redeemCodes(
      batch,
      async (code) => {
        currentCode.value = code;
        if (!isCurrentTarget(target, credential.account_id_v2)) {
          return { retcode: -2, message: "未兑换，窗口已关闭或当前账号已变更" };
        }
        if (!cookie.value) return { retcode: -2, message: "未兑换，登录已失效" };
        return await redeemCode(code, target, { ...cookie.value });
      },
      (result) => {
        currentCode.value = "";
        if (isCurrentTarget(target, credential.account_id_v2)) results.value.push(result);
      },
    );
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : "兑换未能开始，请稍后重试";
  } finally {
    busy.value = false;
    currentCode.value = "";
  }
}
function isCurrentTarget(target: TGApp.Sqlite.Account.Game, accountId: string): boolean {
  const current = selectedRole.value;
  if (!active || !current || !cookie.value) return false;
  return (
    current.gameBiz === target.gameBiz &&
    current.gameUid === target.gameUid &&
    uid.value === target.uid &&
    cookie.value.account_id_v2 === accountId
  );
}
</script>
<style lang="scss" scoped>
.trc-box {
  --redeem-success: #107c10ff;
  --redeem-failure: #b10e1cff;
  --redeem-unknown: #8a4b00ff;

  display: flex;
  width: 100%;
  min-width: 0;
  flex-direction: column;
  color: var(--app-page-content);
  font-family: var(--font-text);
  font-size: 14px;
  gap: 12px;
  line-height: 20px;

  p {
    margin: 0;
  }
}

html.dark .trc-box {
  --redeem-success: var(--tgc-od-green);
  --redeem-failure: var(--tgc-od-red);
  --redeem-unknown: var(--tgc-od-orange);
}

.trc-header {
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.trc-title {
  display: flex;
  min-width: 0;
  align-items: center;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  gap: 8px;
  line-height: 24px;
}

.trc-game-icon {
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  border-radius: 4px;
}

.trc-actions {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 4px;
}

.trc-action {
  min-width: 32px;
  color: var(--app-page-content);

  :deep(.v-icon) {
    font-size: 18px;
  }
}

.trc-target {
  display: flex;
  min-width: 0;
  align-items: center;
  font-size: 12px;
  gap: 8px;
  line-height: 18px;

  > .v-icon {
    flex-shrink: 0;
    opacity: 0.65;
  }
}

.trc-nickname {
  overflow: hidden;
  min-width: 0;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.trc-region,
.trc-uid {
  flex-shrink: 0;
  white-space: nowrap;
}

.trc-region {
  opacity: 0.7;
}

.trc-uid {
  margin-left: auto;
  font-variant-numeric: tabular-nums;
}

.trc-role-menu {
  width: min(280px, calc(100vw - 32px));
  padding: 4px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 12px !important;
  background: var(--app-side-bg) !important;
  box-shadow: 0 4px 16px var(--common-shadow-t-2) !important;
  color: var(--app-side-content) !important;
  font-family: var(--font-text);
}

.trc-role-item {
  min-height: 52px;
  padding: 8px 12px;

  &.v-list-item--disabled {
    // 只淡化不可选角色的信息，保留右侧原因标签的对比度。
    opacity: 1;

    :deep(.v-list-item__content) {
      opacity: 0.6;
    }
  }

  :deep(.v-list-item-title) {
    font-size: 13px;
    line-height: 20px;
  }

  :deep(.v-list-item-subtitle) {
    font-size: 11px;
    line-height: 16px;
  }

  :deep(.v-list-item__spacer) {
    width: 12px;
  }
}

.trc-role-check {
  color: var(--app-side-content);
}

.trc-role-tag {
  display: inline-flex;
  height: 20px;
  box-sizing: border-box;
  flex-shrink: 0;
  align-items: center;
  padding: 0 6px;
  border: 1px solid color-mix(in srgb, currentcolor 30%, transparent);
  border-radius: 4px;
  background: color-mix(in srgb, currentcolor 12%, transparent);
  color: var(--tgc-od-red);
  cursor: help;
  font-size: 11px;
  line-height: 18px;
  pointer-events: auto;
  white-space: nowrap;
}

.trc-role-empty {
  :deep(.v-list-item-title) {
    font-size: 12px;
  }
}

.trc-mode-content {
  // 两个视图共同决定内容区自然高度，只横向切换可见内容。
  display: flex;
  min-width: 0;
  align-items: flex-start;
  overflow-x: clip;
}

.trc-mode-pane {
  min-width: 0;
  flex: 0 0 100%;

  &[aria-hidden="true"] {
    visibility: hidden;
  }
}

.trc-mode-manual > .trc-live-pane {
  margin-left: -100%;
}

.trc-input {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.trc-textarea {
  :deep(.v-field) {
    border-radius: 8px;
    background: var(--box-bg-1);
    font-size: 14px;
  }

  :deep(.v-field__input) {
    line-height: 22px;
  }
}

.trc-note {
  font-size: 12px;
  line-height: 18px;
  opacity: 0.75;
  overflow-wrap: anywhere;
}

.trc-error {
  color: var(--redeem-failure);
  font-size: 12px;
  line-height: 18px;
}

@media (width <= 380px) {
  .trc-target {
    flex-wrap: wrap;
    gap: 4px 8px;
  }

  .trc-nickname {
    max-width: calc(100% - 24px);
  }
}
</style>
