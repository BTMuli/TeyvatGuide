<template>
  <TopOverlay
    ref="overlayPanel"
    v-model="visible"
    :closeDisabled="saving || sharing"
    :contentMaxHeight="sharing ? 'none' : undefined"
    :shareCaption="`游戏卡片 · UID ${maskUid(profileUid)}`"
    :showShare="false"
    :titleId="titleId"
    closeAriaLabel="关闭游戏卡片"
    panelWidth="784px"
  >
    <template #header>
      <div :id="titleId" aria-label="游戏卡片" class="cpgr-heading" role="group">
        <TpAvatar
          v-if="profile && profile.uid === profileUid"
          :data="profile"
          class="cpgr-author"
          position="left"
        />
        <button
          v-if="isOwnProfile && configurableCards.length > 0"
          v-show="!sharing"
          :aria-checked="privacyMixed ? 'mixed' : allPublic"
          :disabled="privacyDisabled"
          :title="privacyMixed ? '部分游戏卡片已公开' : '批量设置游戏卡片可见性'"
          aria-label="批量允许他人查看游戏卡片"
          class="cpgr-privacy"
          data-html2canvas-ignore
          role="checkbox"
          type="button"
          @click="toggleAllPrivacy"
        >
          <span>允许他人查看</span>
          <span :class="{ 'is-on': allPublic, 'is-mixed': privacyMixed }" class="cpgr-toggle">
            <span class="cpgr-toggle-thumb" />
          </span>
        </button>
      </div>
    </template>
    <template #actions>
      <v-btn
        v-show="!sharing"
        :disabled="loading || !!error || cards.length === 0 || saving || opening || sharing"
        :loading="sharing"
        aria-label="分享游戏卡片"
        density="comfortable"
        icon="mdi-share-variant"
        title="分享游戏卡片"
        type="button"
        variant="text"
        @click="shareCards"
      />
      <v-btn
        v-show="!sharing"
        :disabled="saving || sharing"
        aria-label="关闭游戏卡片"
        density="comfortable"
        icon="mdi-close"
        title="关闭游戏卡片"
        type="button"
        variant="text"
        @click="visible = false"
      />
    </template>
    <TStatePanel v-if="loading" message="正在加载游戏卡片…" variant="loading" />
    <TStatePanel v-else-if="error" :message="error" variant="error" @retry="loadCards" />
    <TStatePanel
      v-else-if="cards.length === 0"
      icon="mdi-card-account-details-outline"
      message="暂无游戏卡片"
      variant="empty"
    />
    <ul v-else aria-label="游戏卡片列表" class="cpgr-list">
      <li
        v-for="(card, index) in cards"
        :key="card.game_id + ':' + card.game_role_id + ':' + card.region"
        :class="{
          'is-featured': index === 0 && cards.length % 2 === 1,
          'is-clickable': card.url && card.has_role && !opening && !saving && !sharing,
        }"
        class="cpgr-card"
        @click="openCard(card)"
      >
        <img
          v-if="card.background_image_v2 || card.background_image"
          :src="card.background_image_v2 || card.background_image"
          alt=""
          class="cpgr-background"
          loading="lazy"
        />
        <div class="cpgr-content">
          <div class="cpgr-card-header">
            <img
              v-if="getGameIcon(card)"
              :src="getGameIcon(card)"
              :alt="card.game_name"
              class="cpgr-icon"
            />
            <div class="cpgr-identity">
              <template v-if="card.has_role && (isOwnProfile || card.is_public)">
                <strong>{{ card.nickname }}</strong>
                <span>{{ card.region_name }} {{ card.level }}级</span>
              </template>
              <strong v-else>{{ card.game_name }}</strong>
            </div>
            <button
              v-if="isOwnProfile && getCardSwitch(card)"
              v-show="!sharing"
              :aria-checked="isCardPublic(card)"
              :aria-label="`${card.game_name}：允许他人查看游戏卡片`"
              :disabled="privacyDisabled"
              class="cpgr-privacy"
              data-html2canvas-ignore
              role="switch"
              type="button"
              @click.stop="toggleCardPrivacy(card)"
            >
              <span>允许他人查看</span>
              <span :class="{ 'is-on': isCardPublic(card) }" class="cpgr-toggle">
                <span class="cpgr-toggle-thumb" />
              </span>
            </button>
            <button
              v-if="card.url && card.has_role"
              v-show="!sharing"
              :aria-label="`查看${card.game_name}战绩`"
              :disabled="opening || saving || sharing"
              class="cpgr-open"
              data-html2canvas-ignore
              type="button"
              @click.stop="openCard(card)"
            >
              <v-icon aria-hidden="true" size="18">mdi-chevron-right</v-icon>
            </button>
          </div>
          <template v-if="card.has_role && (isOwnProfile || card.is_public)">
            <dl class="cpgr-stats">
              <div v-for="item in card.data" :key="item.name" class="cpgr-stat">
                <dd>
                  <span v-if="item.type === 1">{{ item.value }}</span>
                  <img
                    v-else
                    :src="item.value"
                    :alt="item.name"
                    class="cpgr-value-image"
                    loading="lazy"
                  />
                </dd>
                <dt>{{ item.name }}</dt>
              </div>
            </dl>
          </template>
          <p v-else class="cpgr-unavailable">
            {{ card.has_role ? "该用户未公开游戏数据" : "暂未绑定游戏角色" }}
          </p>
        </div>
      </li>
    </ul>
  </TopOverlay>
</template>

<script lang="ts" setup>
import TStatePanel from "@comp/app/t-state-panel.vue";
import TopOverlay from "@comp/app/top-overlay.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import TpAvatar from "@comp/viewPost/tp-avatar.vue";
import { useCommunityProfile } from "@hooks/useCommunityProfile.js";
import recordReq from "@req/recordReq.js";
import useBBSStore from "@store/bbs.js";
import useUserStore from "@store/user.js";
import TGClient from "@utils/app/TGClient.js";
import { maskUid, maskUidName } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGShare from "@utils/share/TGShare.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import {
  computed,
  nextTick,
  onBeforeUnmount,
  ref,
  shallowRef,
  useId,
  useTemplateRef,
  watch,
} from "vue";

const visible = defineModel<boolean>({ required: true });
const titleId = useId();
const { profileUid, profile, isOwnProfile, canViewProfile } = useCommunityProfile();
const { uid, cookie } = storeToRefs(useUserStore());
const { gameList } = storeToRefs(useBBSStore());
const cards = shallowRef<Array<TGApp.Game.Record.Card>>([]);
const loading = ref<boolean>(false);
const error = ref<string>("");
const opening = ref<boolean>(false);
const loadedProfileUid = ref<string>("");
const overlayPanel = useTemplateRef<InstanceType<typeof TopOverlay>>("overlayPanel");
const sharing = ref<boolean>(false);
const saving = ref<boolean>(false);
const cardVisibilitySwitchId = 1;
const configurableCards = computed<Array<TGApp.Game.Record.Card>>(() =>
  cards.value.filter((card) => getCardSwitch(card) !== undefined),
);
const allPublic = computed<boolean>(
  () => configurableCards.value.length > 0 && configurableCards.value.every(isCardPublic),
);
const privacyMixed = computed<boolean>(
  () => !allPublic.value && configurableCards.value.some(isCardPublic),
);
const privacyDisabled = computed<boolean>(
  () =>
    loading.value ||
    saving.value ||
    sharing.value ||
    opening.value ||
    !canViewProfile.value ||
    loadedProfileUid.value !== profileUid.value,
);
let requestVersion = 0;
let active = true;

watch(
  [
    visible,
    profileUid,
    canViewProfile,
    uid,
    () => cookie.value?.account_id_v2,
    () => cookie.value?.cookie_token_v2,
    () => cookie.value?.ltuid_v2,
    () => cookie.value?.ltoken_v2,
    () => cookie.value?.mid,
    () => cookie.value?.stuid,
    () => cookie.value?.stoken,
  ],
  () => void loadCards(),
  { immediate: true, flush: "sync" },
);

onBeforeUnmount(() => {
  active = false;
  requestVersion += 1;
});

async function loadCards(): Promise<void> {
  const version = ++requestVersion;
  cards.value = [];
  loadedProfileUid.value = "";
  error.value = "";
  loading.value = false;
  if (!visible.value) return;
  const currentCookie = cookie.value;
  if (!canViewProfile.value || currentCookie === undefined) {
    error.value = "当前账号凭据不可用，请重新登录米游社账号。";
    return;
  }
  const targetUid = profileUid.value;
  loading.value = true;
  try {
    const response = await recordReq.card({ ...currentCookie }, targetUid);
    if (!active || version !== requestVersion) return;
    if (response.retcode !== 0) throw new Error(`[${response.retcode}] ${response.message}`);
    cards.value = response.data.list;
    loadedProfileUid.value = targetUid;
  } catch (cause) {
    if (!active || version !== requestVersion) return;
    error.value = TGHttps.getErrMsg(cause);
    showSnackbar.error(`加载游戏卡片失败：${error.value}`);
    await TGLogger.Error(`[CommunityGameRecords][loadCards] ${error.value}`);
  } finally {
    if (active && version === requestVersion) loading.value = false;
  }
}

function getCardSwitch(card: TGApp.Game.Record.Card): TGApp.Game.Record.CardDataSwitch | undefined {
  return card.data_switches.find((item) => item.switch_id === cardVisibilitySwitchId);
}

function isCardPublic(card: TGApp.Game.Record.Card): boolean {
  return getCardSwitch(card)?.is_public ?? card.is_public;
}

function toggleAllPrivacy(): void {
  void updatePrivacy(configurableCards.value, !allPublic.value);
}

function toggleCardPrivacy(card: TGApp.Game.Record.Card): void {
  void updatePrivacy([card], !isCardPublic(card));
}

async function updatePrivacy(
  targets: Array<TGApp.Game.Record.Card>,
  isPublic: boolean,
): Promise<void> {
  if (
    privacyDisabled.value ||
    !isOwnProfile.value ||
    uid.value !== loadedProfileUid.value ||
    cookie.value === undefined
  )
    return;
  const changes = targets.filter(
    (card) =>
      cards.value.includes(card) &&
      getCardSwitch(card) !== undefined &&
      isCardPublic(card) !== isPublic,
  );
  if (changes.length === 0) return;
  const version = requestVersion;
  const targetUid = loadedProfileUid.value;
  const snapshot = { ...cookie.value };
  const isCurrent = (): boolean =>
    active &&
    version === requestVersion &&
    isOwnProfile.value &&
    profileUid.value === targetUid &&
    uid.value === targetUid;
  let updated = 0;
  let failed = 0;
  let firstError = "";
  saving.value = true;
  try {
    for (const card of changes) {
      if (!isCurrent()) return;
      try {
        const response = await recordReq.changeDataSwitch(
          snapshot,
          card.game_id,
          cardVisibilitySwitchId,
          isPublic,
        );
        if (!isCurrent()) return;
        if (response.retcode !== 0) throw new Error(`[${response.retcode}] ${response.message}`);
        cards.value = cards.value.map((item) =>
          item === card
            ? {
                ...item,
                is_public: isPublic,
                data_switches: item.data_switches.map((dataSwitch) =>
                  dataSwitch.switch_id === cardVisibilitySwitchId
                    ? { ...dataSwitch, is_public: isPublic }
                    : dataSwitch,
                ),
              }
            : item,
        );
        updated += 1;
      } catch (cause) {
        if (!isCurrent()) return;
        failed += 1;
        firstError ||= TGHttps.getErrMsg(cause);
        await TGLogger.Error(
          `[CommunityGameRecords][updatePrivacy][${card.game_id}] ${TGHttps.getErrMsg(cause)}`,
        );
      }
    }
    if (!isCurrent()) return;
    if (failed > 0) {
      showSnackbar.error(`已更新 ${updated} 张卡片，${failed} 张失败：${firstError}`);
    } else {
      showSnackbar.success("已更新游戏卡片隐私设置");
    }
  } finally {
    if (active) saving.value = false;
  }
}

async function shareCards(): Promise<void> {
  const panel = overlayPanel.value?.panel ?? null;
  if (
    sharing.value ||
    saving.value ||
    loading.value ||
    error.value ||
    cards.value.length === 0 ||
    panel === null ||
    loadedProfileUid.value !== profileUid.value
  )
    return;
  const version = requestVersion;
  const filename = `游戏卡片_${maskUidName(loadedProfileUid.value)}`;
  const content = overlayPanel.value?.content;
  const scrollTop = content?.scrollTop ?? 0;
  sharing.value = true;
  try {
    await showLoading.start("正在生成游戏卡片分享图", filename, 0);
    await nextTick();
    if (!active || requestVersion !== version) throw new Error("用户信息已变化，请重新分享");
    await TGShare.modern(filename, panel, 2, false, {
      bakeBackdrop: true,
      ppx: 16,
      onProgress: showLoading.share(),
      onCloneNode: (cloned) => {
        if (!active || requestVersion !== version) throw new Error("用户信息已变化，请重新分享");
        if (cloned instanceof HTMLElement) {
          const caption = cloned.querySelector<HTMLElement>(".tolp-share");
          if (caption !== null) caption.style.whiteSpace = "nowrap";
        }
      },
    });
  } catch (cause) {
    showSnackbar.error(`分享游戏卡片失败：${TGHttps.getErrMsg(cause)}`);
    await TGLogger.Error(`[CommunityGameRecords][shareCards] ${TGHttps.getErrMsg(cause)}`);
  } finally {
    if (active) sharing.value = false;
    await nextTick();
    if (active && version === requestVersion && content) content.scrollTop = scrollTop;
    await showLoading.end();
  }
}

function getGameIcon(card: TGApp.Game.Record.Card): string {
  const game = gameList.value.find((item) => item.id === card.game_id);
  return game?.app_icon || game?.icon || card.logo;
}

async function openCard(card: TGApp.Game.Record.Card): Promise<void> {
  if (
    opening.value ||
    saving.value ||
    sharing.value ||
    !canViewProfile.value ||
    loadedProfileUid.value !== profileUid.value ||
    !cards.value.includes(card) ||
    !card.has_role ||
    !card.url
  )
    return;
  let targetUrl: URL;
  try {
    targetUrl = new URL(card.url);
    if (
      targetUrl.protocol !== "https:" ||
      ![
        "act.mihoyo.com",
        "act.miyoushe.com",
        "webstatic.mihoyo.com",
        "webstatic.miyoushe.com",
      ].includes(targetUrl.hostname)
    )
      throw new Error("游戏卡片链接无效");
    targetUrl.searchParams.set("user_id", loadedProfileUid.value);
    targetUrl.searchParams.set("uid", loadedProfileUid.value);
    targetUrl.searchParams.set("game_id", String(card.game_id));
  } catch {
    showSnackbar.error("游戏卡片链接无效");
    return;
  }
  opening.value = true;
  try {
    await TGClient.open("web_act_thin", targetUrl.href);
  } catch (cause) {
    await TGLogger.Error(`[CommunityGameRecords][openCard] ${TGHttps.getErrMsg(cause)}`);
  } finally {
    if (active) opening.value = false;
  }
}
</script>

<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.cpgr-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
}

.cpgr-author {
  min-width: 0;
  flex: 0 1 auto;
}

.cpgr-privacy {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  padding: 4px 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font: inherit;
  font-size: 12px;
  gap: 8px;
  line-height: 16px;
  white-space: nowrap;

  &:disabled {
    cursor: default;
    opacity: 0.5;
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 2px;
  }
}

.cpgr-toggle {
  display: inline-flex;
  width: 32px;
  height: 18px;
  box-sizing: border-box;
  flex-shrink: 0;
  align-items: center;
  padding: 2px;
  border: 1px solid color-mix(in srgb, currentcolor 50%, transparent);
  border-radius: 12px;
  background: color-mix(in srgb, currentcolor 12%, transparent);

  .cpgr-toggle-thumb {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: currentcolor;
  }

  &.is-on {
    justify-content: flex-end;
    border-color: var(--tgc-od-green);
    background: var(--tgc-od-green);
    color: var(--tgc-dark-5);
  }

  &.is-mixed {
    justify-content: center;
    border-color: var(--tgc-od-orange);
    background: var(--tgc-od-orange);
    color: var(--tgc-dark-5);

    .cpgr-toggle-thumb {
      height: 2px;
      border-radius: 0;
    }
  }
}

.cpgr-list {
  display: grid;
  flex-shrink: 0;
  padding: 4px 8px;
  margin: 0;
  gap: 12px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  list-style: none;
}

.cpgr-card {
  @include github-styles.github-card;

  position: relative;
  display: flex;
  overflow: hidden;
  min-width: 0;
  min-height: 0;
  box-sizing: border-box;
  border-radius: 8px;
  aspect-ratio: 65 / 22;
  background: var(--tgc-dark-5);
  color: var(--tgc-white-1);

  &.is-clickable {
    cursor: pointer;
  }
}

.dark .cpgr-card {
  @include github-styles.github-card("dark");

  background: var(--tgc-dark-5);
}

.cpgr-background {
  position: absolute;
  width: 100%;
  height: 100%;
  inset: 0;
  object-fit: cover;
  object-position: right center;
  pointer-events: none;
}

.cpgr-content {
  position: relative;
  display: flex;
  width: 100%;
  min-width: 0;
  box-sizing: border-box;
  flex: 1;
  flex-direction: column;
  justify-content: space-between;
  padding: 8px;
  gap: 4px;
}

.cpgr-card-header,
.cpgr-stats,
.cpgr-unavailable {
  border: 1px solid color-mix(in srgb, var(--tgc-white-1) 16%, transparent);
  border-radius: 8px;
  -webkit-backdrop-filter: blur(4px);
  backdrop-filter: blur(4px);
  background: color-mix(in srgb, var(--tgc-dark-5) 20%, transparent);
}

.cpgr-card-header {
  display: flex;
  min-height: 28px;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  padding: 4px;
  background: color-mix(in srgb, var(--tgc-dark-5) 30%, transparent);
  gap: 8px;
}

.cpgr-icon {
  width: 34px;
  height: 34px;
  flex-shrink: 0;
  border-radius: 8px;
  object-fit: contain;
}

.cpgr-identity {
  display: flex;
  min-width: 0;
  flex: 1 1 auto;
  flex-direction: column;

  strong {
    overflow: hidden;
    font-size: 14px;
    font-weight: 600;
    line-height: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  span {
    overflow: hidden;
    font-size: 12px;
    line-height: 16px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
}

.cpgr-open {
  display: inline-flex;
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: inherit;
  cursor: pointer;

  &:disabled {
    cursor: default;
    opacity: 0.5;
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 2px;
  }

  &:hover:not(:disabled) {
    background: var(--common-shadow-1);
  }
}

.cpgr-stats {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  padding: 8px;
  margin: 0;
  gap: 12px;
}

.cpgr-stat {
  display: flex;
  min-width: 0;
  flex: 0 0 auto;
  flex-direction: column;
  align-items: center;
  padding: 0 4px;
  gap: 4px;
  text-align: center;

  dd {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    line-height: 20px;
    white-space: nowrap;
  }

  dt {
    font-size: 12px;
    line-height: 16px;
    white-space: nowrap;
  }
}

.cpgr-value-image {
  display: block;
  max-width: 100%;
  height: 20px;
  object-fit: contain;
}

.cpgr-unavailable {
  padding: 12px;
  margin: 0;
  font-size: 14px;
}

.cpgr-card.is-featured {
  width: calc((100% - 12px) / 2);
  grid-column: span 2;
  justify-self: center;
}

@media (width <= 1000px) {
  .cpgr-list {
    grid-template-columns: minmax(0, 1fr);
  }

  .cpgr-card.is-featured {
    width: auto;
    grid-column: auto;
    justify-self: stretch;
  }
}
</style>
