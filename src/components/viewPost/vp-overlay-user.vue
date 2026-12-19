<template>
  <Teleport to="body">
    <TopOverlay
      v-model="visible"
      :showShare="false"
      :titleId
      closeAriaLabel="关闭用户动态浮窗"
      contentMaxHeight="none"
      panelWidth="min(760px, calc(100vw - 120px))"
    >
      <template #header>
        <div v-if="userInfo" class="vp-ou-user" @click="toCurrentUserProfile()">
          <div class="vp-ouu-avatar-wrap">
            <div class="vp-ouu-avatar">
              <img v-if="avatarUrl.endsWith('.gif')" :src="avatarUrl" alt="avatar" />
              <TMiImg v-else :ori="true" :src="avatarUrl" alt="avatar" />
            </div>
            <div v-if="userInfo.pendant !== ''" class="vp-ouu-pendant">
              <TMiImg :ori="true" :src="userInfo.pendant" alt="pendant" />
            </div>
          </div>
          <div class="vp-ouu-right">
            <div class="vp-ouu-title-row">
              <h2 :id="titleId" class="vp-ouu-nickname">{{ userInfo.nickname }}</h2>
              <span class="vp-ouu-level">Lv.{{ userInfo.level_exp.level }}</span>
              <span class="vp-ouu-meta">UID {{ userInfo.uid }}</span>
              <span v-if="userInfo.ip_region" class="vp-ouu-meta">IP {{ userInfo.ip_region }}</span>
            </div>
            <div v-if="userDesc" :title="userDesc" class="vp-ouu-desc">{{ userDesc }}</div>
          </div>
        </div>
        <h2 v-else :id="titleId" class="vp-ou-fallback-title">用户动态</h2>
        <button
          v-if="canFollow && followState"
          :aria-label="followState.label"
          :class="{ following: followRelation?.is_following }"
          :disabled="followLoading"
          :title="followState.label"
          class="vp-ou-follow"
          type="button"
          @click.stop="toggleFollow()"
        >
          <v-progress-circular v-if="followLoading" indeterminate size="14" tag="span" width="2" />
          <v-icon v-else aria-hidden="true" size="16">{{ followState.icon }}</v-icon>
          <span>{{ followState.shortText }}</span>
        </button>
      </template>
      <div ref="listRef" class="vp-ou-list">
        <div v-if="load && results.length === 0" class="vp-ou-state">
          <v-progress-circular color="var(--tgc-od-blue)" indeterminate size="24" />
          <span>正在加载用户帖子…</span>
        </div>
        <div v-else-if="results.length === 0" class="vp-ou-state">暂无已发布帖子</div>
        <TPostCard
          v-for="post in results"
          :key="post.post.post_id"
          :listMode="true"
          :post
          class="vp-ou-item"
          @user-click="toUserProfile"
        />
      </div>
    </TopOverlay>
  </Teleport>
</template>
<script lang="ts" setup>
import TMiImg from "@comp/app/t-mi-img.vue";
import TPostCard from "@comp/app/t-postcard.vue";
import TopOverlay from "@comp/app/top-overlay.vue";
import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import { useBoxReachBottom } from "@hooks/reachBottom.js";
import bbsReq from "@req/bbsReq.js";
import communityReq from "@req/communityReq.js";
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useUserStore from "@store/user.js";
import { getUserAvatar } from "@utils/common/toolFunc.js";
import { openCommunityProfile } from "@utils/community/profile.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, ref, shallowRef, useId, useTemplateRef, watch } from "vue";

type ToPostUserProps = { gid: number; uid: string; postId?: string };
type FollowState = { icon: string; label: string; shortText: string };
type AccountSnapshot = {
  uid: string;
  targetUid: string;
  cookie: TGApp.App.Account.Cookie;
};

const listEl = useTemplateRef<HTMLElement>("listRef");
const { isReachBottom } = useBoxReachBottom(listEl);

const props = defineProps<ToPostUserProps>();
const visible = defineModel<boolean>();
const titleId = useId();
const { isLogin } = storeToRefs(useAppStore());
const { uid: accountUid, cookie } = storeToRefs(useUserStore());
const offset = ref<string>();
const isLast = ref<boolean>(false);
const load = ref<boolean>(false);
const userInfo = shallowRef<TGApp.BBS.User.Info>();
const followRelation = shallowRef<TGApp.BBS.User.FollowRelation>();
const followLoading = ref<boolean>(false);
const results = shallowRef<Array<TGApp.BBS.Post.FullData>>([]);
let activeSessionId = 0;
let activeTargetUid = "";

const canFollow = computed<boolean>(() => getAccountSnapshot() !== undefined);
const followState = computed<FollowState | undefined>(() => {
  const relation = followRelation.value;
  if (relation === undefined) return undefined;
  if (relation.is_following && relation.is_followed) {
    return {
      icon: "mdi-account-multiple-check-outline",
      label: "互关，点击取关",
      shortText: "互关",
    };
  }
  if (relation.is_following) {
    return { icon: "mdi-account-check-outline", label: "已关注，点击取关", shortText: "已关注" };
  }
  if (relation.is_followed) {
    return { icon: "mdi-account-heart-outline", label: "粉丝，点击回关", shortText: "回关" };
  }
  return { icon: "mdi-account-plus-outline", label: "未关注，点击关注", shortText: "关注" };
});
const avatarUrl = computed<string>(() => {
  if (!userInfo.value) return "";
  return getUserAvatar(userInfo.value);
});
const userDesc = computed<string>(() => {
  if (!userInfo.value) return "";
  if (userInfo.value.certification.label !== "") return userInfo.value.certification.label;
  return userInfo.value.introduce;
});
const levelColor = computed<string>(() => {
  if (!userInfo.value) return "var(--tgc-od-white)";
  const level = userInfo.value.level_exp.level;
  if (level < 5) return "var(--tgc-od-green)";
  if (level < 9) return "var(--tgc-od-blue)";
  if (level < 13) return "var(--tgc-od-purple)";
  if (level > 12) return "var(--tgc-od-orange)";
  return "var(--tgc-od-white)";
});

function resetUserSession(nextUid: string): number {
  const sessionId = ++activeSessionId;
  activeTargetUid = nextUid;
  offset.value = "";
  isLast.value = false;
  load.value = false;
  followLoading.value = false;
  results.value = [];
  userInfo.value = undefined;
  followRelation.value = undefined;
  return sessionId;
}

function isActiveRequest(sessionId: number, targetUid: string): boolean {
  return (
    Boolean(visible.value) &&
    sessionId === activeSessionId &&
    props.uid === targetUid &&
    activeTargetUid === targetUid
  );
}

watch(
  () => isReachBottom.value,
  async () => {
    if (!isReachBottom.value || !visible.value || !props.uid) return;
    await loadPosts(activeSessionId, props.uid);
  },
);

watch(
  () => <const>[Boolean(visible.value), props.uid, props.gid],
  ([isOpen, nextUid, nextGid], prev) => {
    const uidChanged = nextUid !== prev?.[1] || nextGid !== prev?.[2];
    if (!isOpen) {
      activeSessionId += 1;
      load.value = false;
      followLoading.value = false;
      if (uidChanged) {
        activeTargetUid = "";
        offset.value = "";
        isLast.value = false;
        results.value = [];
        userInfo.value = undefined;
        followRelation.value = undefined;
      }
      return;
    }
    if (!nextUid) return;
    const needReset = uidChanged || activeTargetUid !== nextUid;
    const sessionId = needReset ? resetUserSession(nextUid) : ++activeSessionId;
    activeTargetUid = nextUid;
    load.value = false;
    if (!userInfo.value || userInfo.value.uid !== nextUid) {
      void loadUser(sessionId, nextUid, nextGid);
    }
    if (results.value.length === 0 && !isLast.value) {
      void loadPosts(sessionId, nextUid);
    }
  },
  { immediate: true },
);

async function loadUser(sessionId: number, targetUid: string, targetGid: number): Promise<void> {
  if (!isActiveRequest(sessionId, targetUid)) return;
  followLoading.value = false;
  followRelation.value = undefined;
  let resp: TGApp.BBS.User.InfoResp | undefined;
  try {
    resp = await bbsReq.otherUserInfo(targetGid.toString(), targetUid, cookie.value);
    if (!isActiveRequest(sessionId, targetUid)) return;
    if (resp.retcode !== 0) {
      showSnackbar.warn(`[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[vp-overlay-user] 获取用户信息失败：[${resp.retcode}] ${resp.message}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    if (!isActiveRequest(sessionId, targetUid)) return;
    showSnackbar.error(`获取用户信息失败：${errMsg}`);
    await TGLogger.Error(`[vp-overlay-user] 获取用户信息异常：${errMsg}`);
    return;
  }
  if (!isActiveRequest(sessionId, targetUid)) return;
  if (resp.data.user_info.uid !== targetUid) return;
  userInfo.value = resp.data.user_info;
  followRelation.value = resp.data.follow_relation;
}

async function toCurrentUserProfile(): Promise<void> {
  await openCommunityProfile(props.uid, props.gid);
}

async function toUserProfile(user: TGApp.BBS.Post.User, gid: number): Promise<void> {
  await openCommunityProfile(user.uid, gid);
}

/**
 * 获取当前账户与目标用户的可关注快照
 * @since Beta v0.13.2
 * @returns 账户快照；未登录、凭据不可用或目标为本人时返回 undefined
 */
function getAccountSnapshot(): AccountSnapshot | undefined {
  const targetUid = userInfo.value?.uid.trim();
  const accountCookie = cookie.value;
  if (!isLogin.value || !accountUid.value || !accountCookie || !targetUid) return undefined;
  if (targetUid === accountUid.value.trim()) return undefined;
  if (accountCookie.account_id_v2.trim() === "" || accountCookie.cookie_token_v2.trim() === "")
    return undefined;
  return { uid: accountUid.value, targetUid, cookie: { ...accountCookie } };
}

/**
 * 校验关注操作前后的账户与目标用户是否一致
 * @since Beta v0.13.2
 * @param snapshot - 操作前的账户快照
 * @returns 账户与目标用户是否仍与快照一致
 */
function isCurrentAccount(snapshot: AccountSnapshot): boolean {
  const accountCookie = cookie.value;
  return (
    isLogin.value &&
    accountUid.value === snapshot.uid &&
    userInfo.value?.uid.trim() === snapshot.targetUid &&
    accountCookie?.account_id_v2 === snapshot.cookie.account_id_v2 &&
    accountCookie?.cookie_token_v2 === snapshot.cookie.cookie_token_v2
  );
}

/**
 * 切换对目标用户的关注状态
 * @since Beta v0.14.4
 * @returns 无返回值
 */
async function toggleFollow(): Promise<void> {
  const relation = followRelation.value;
  const snapshot = getAccountSnapshot();
  if (relation === undefined || snapshot === undefined || followLoading.value) return;
  const sessionId = activeSessionId;
  const follow = !relation.is_following;
  if (!follow) {
    const nickname = userInfo.value?.nickname.trim() || `用户 ${snapshot.targetUid}`;
    const confirmed = await showDialog.checkF({
      cancelLabel: "继续关注",
      confirmLabel: "取消关注",
      text: `确定要取消关注“${nickname}”吗？`,
      title: "取消关注",
    });
    if (
      !confirmed ||
      !isActiveRequest(sessionId, snapshot.targetUid) ||
      !isCurrentAccount(snapshot)
    )
      return;
  }
  followLoading.value = true;
  try {
    const response = await communityReq.setFollow(snapshot.cookie, snapshot.targetUid, follow);
    if (!isActiveRequest(sessionId, snapshot.targetUid) || !isCurrentAccount(snapshot)) return;
    if (response.retcode !== 0) throw new Error(`[${response.retcode}] ${response.message}`);
    followRelation.value = { ...relation, is_following: follow };
    showSnackbar.success(follow ? "关注成功" : "已取消关注");
  } catch (cause) {
    if (!isActiveRequest(sessionId, snapshot.targetUid) || !isCurrentAccount(snapshot)) return;
    showSnackbar.error(`${follow ? "关注" : "取消关注"}失败：${TGHttps.getErrMsg(cause)}`);
  } finally {
    if (sessionId === activeSessionId) followLoading.value = false;
  }
}

async function loadPosts(sessionId: number, targetUid: string): Promise<void> {
  if (!isActiveRequest(sessionId, targetUid) || load.value) return;
  if (isLast.value) {
    showSnackbar.warn("没有更多了");
    return;
  }
  load.value = true;
  let resp: TGApp.BBS.Post.UserPostResp | undefined;
  try {
    resp = await postReq.user.post(targetUid, 0, offset.value);
    if (!isActiveRequest(sessionId, targetUid)) return;
    if (resp.retcode !== 0) {
      showSnackbar.warn(`[${resp.retcode}] ${resp.message}`);
      load.value = false;
      visible.value = false;
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    if (!isActiveRequest(sessionId, targetUid)) return;
    showSnackbar.error(`获取用户帖子失败：${errMsg}`);
    await TGLogger.Error(`[VpOverlayUser] 获取用户帖子异常`);
    await TGLogger.Error(`[VpOverlayUser] ${e}`);
    load.value = false;
    visible.value = false;
    return;
  }
  if (!isActiveRequest(sessionId, targetUid)) return;
  offset.value = resp.data.next_offset;
  isLast.value = resp.data.is_last;
  results.value = results.value.concat(resp.data.list);
  load.value = false;
  showSnackbar.success(`成功加载 ${resp.data.list.length} 条数据`);
}
</script>
<style lang="scss" scoped>
.vp-ou-fallback-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.vp-ou-user {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  border-radius: 4px;
  cursor: pointer;
  gap: 8px;
}

.vp-ouu-avatar-wrap {
  position: relative;
  display: flex;
  width: 48px;
  height: 48px;
  box-sizing: border-box;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 4px;
}

.vp-ouu-avatar {
  display: flex;
  width: 40px;
  height: 40px;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: var(--common-shadow-1);

  img {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    object-fit: contain;
  }
}

.vp-ouu-pendant {
  position: absolute;
  top: 0;
  left: 0;
  display: flex;
  width: 48px;
  height: 48px;
  align-items: center;
  justify-content: center;

  img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
}

.vp-ouu-right {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.vp-ouu-title-row {
  display: flex;
  min-width: 0;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 8px;
}

.vp-ouu-nickname {
  overflow: hidden;
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 16px;
  font-weight: normal;
  line-height: 22px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.vp-ouu-level {
  display: inline-flex;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 0 4px;
  border-radius: 2px;
  background: v-bind(levelColor); /* stylelint-disable-line value-keyword-case */
  color: var(--tgc-white-1);
  font-family: var(--font-title);
  font-size: 11px;
  font-weight: normal;
  line-height: 16px;
}

.vp-ouu-desc {
  overflow: hidden;
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.vp-ouu-meta {
  flex-shrink: 0;
  padding: 0 6px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-4);
  font-size: 11px;
  line-height: 16px;
}

.vp-ou-follow {
  @media (prefers-reduced-motion: reduce) {
    transition: none;
  }

  display: inline-flex;
  height: 32px;
  box-sizing: border-box;
  flex-shrink: 0;
  align-items: center;
  justify-content: center;
  padding: 0 10px;
  border: 1px solid var(--common-shadow-1);
  border-radius: 4px;
  background: var(--box-bg-2);
  color: var(--box-text-1);
  column-gap: 4px;
  cursor: pointer;
  font-size: 12px;
  transition:
    background-color var(--motion-duration-fast) var(--motion-ease-standard),
    border-color var(--motion-duration-fast) var(--motion-ease-standard);

  &.following {
    border-color: var(--tgc-od-green);
    color: var(--tgc-od-green);
  }

  &:disabled {
    cursor: default;
    opacity: 0.7;
  }

  &:focus-visible {
    outline: 2px solid var(--tgc-od-orange);
    outline-offset: 2px;
  }

  &:hover:not(:disabled) {
    border-color: var(--common-shadow-2);
    background: var(--box-bg-3);
  }
}

.vp-ou-list {
  position: relative;
  display: flex;
  width: 100%;
  max-height: 520px;
  box-sizing: border-box;
  flex-direction: column;
  padding-right: 4px;
  overflow-y: auto;
  row-gap: 8px;
}

.vp-ou-state {
  display: flex;
  min-height: 140px;
  align-items: center;
  justify-content: center;
  color: var(--box-text-4);
  font-size: 13px;
  gap: 8px;
}

.vp-ou-item {
  height: 162px;
  box-sizing: border-box;
  flex-shrink: 0;
}
</style>
