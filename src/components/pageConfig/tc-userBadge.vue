<template>
  <v-card class="tcu-box">
    <template #prepend>
      <v-avatar :image="userInfo.avatar" />
    </template>
    <template #title>{{ userInfo.nickname }}</template>
    <template #subtitle>{{ maskUid(userInfo.uid) }}</template>
    <template #text>{{ userInfo.desc }}</template>
    <template #append>
      <v-menu location="start">
        <template #activator="{ props }">
          <v-btn
            aria-label="切换默认游戏账户"
            icon="mdi-gamepad-variant"
            title="切换默认游戏账户"
            v-bind="props"
            variant="outlined"
            @click="showAccounts()"
          />
        </template>
        <v-list>
          <v-list-item
            v-for="ac in gameAccounts"
            :key="ac.gameUid"
            @click="handleSwitchGameAccount(ac.gameUid)"
          >
            <v-list-item-title>{{ ac.nickname }}</v-list-item-title>
            <v-list-item-subtitle>
              {{ maskUidTail(ac.gameUid) }}({{ ac.regionName }})
            </v-list-item-subtitle>
            <template #append>
              <div v-if="ac.gameUid === account.gameUid" title="当前登录账号">
                <v-icon color="var(--tgc-od-green)">mdi-check</v-icon>
              </div>
            </template>
          </v-list-item>
        </v-list>
      </v-menu>
    </template>
    <template #actions>
      <v-spacer />
      <v-btn
        :disabled="uid === undefined"
        aria-label="刷新用户信息"
        icon="mdi-refresh"
        title="刷新用户信息"
        variant="outlined"
        @click="confirmRefreshUser(uid!)"
      />
      <v-btn
        :disabled="cookie === undefined"
        aria-label="复制 Cookie"
        icon="mdi-cookie"
        title="复制 Cookie"
        variant="outlined"
        @click="confirmCopyCookie"
      />
      <v-menu location="start">
        <template #activator="{ props }">
          <v-btn
            aria-label="切换账户"
            icon="mdi-account-switch"
            title="切换账户"
            v-bind="props"
            variant="outlined"
            @click="showMenu"
          />
        </template>
        <v-list>
          <v-list-item v-for="ac in accounts" :key="ac.uid">
            <template #prepend>
              <v-avatar>
                <v-img :src="ac.brief.avatar" alt="avatar" />
              </v-avatar>
            </template>
            <v-list-item-title>{{ ac.brief.nickname }}</v-list-item-title>
            <v-list-item-subtitle>{{ maskUid(ac.brief.uid) }}</v-list-item-subtitle>
            <template #append>
              <div v-if="ac.uid === uid" title="当前登录账号">
                <v-icon color="var(--tgc-od-green)">mdi-account-check</v-icon>
              </div>
              <button
                v-else
                aria-label="切换用户"
                class="tg-icon-button"
                title="切换用户"
                type="button"
                @click="loadAccount(ac.uid)"
              >
                <v-icon aria-hidden="true" icon="mdi-account-convert" size="small" />
              </button>
              <button
                aria-label="删除用户"
                class="tcu-btn tg-icon-button"
                title="删除用户"
                type="button"
                @click="clearUser(ac)"
              >
                <v-icon
                  aria-hidden="true"
                  color="var(--tgc-od-red)"
                  icon="mdi-delete"
                  size="small"
                />
              </button>
            </template>
          </v-list-item>
        </v-list>
      </v-menu>
      <v-menu location="start">
        <template #activator="{ props }">
          <v-btn
            aria-label="添加账户"
            icon="mdi-account-plus"
            title="添加账户"
            v-bind="props"
            variant="outlined"
          />
        </template>
        <v-list>
          <v-list-item append-icon="mdi-cellphone" @click="tryCaptchaLogin()">
            <v-list-item-title>验证码登录✨推荐</v-list-item-title>
            <v-list-item-subtitle>使用手机号登录</v-list-item-subtitle>
          </v-list-item>
          <v-list-item @click="tryCodeLogin()">
            <v-list-item-title>扫码登录</v-list-item-title>
            <v-list-item-subtitle>使用米游社扫码登录</v-list-item-subtitle>
            <template #append>
              <img alt="launcher" class="menu-icon" src="/platforms/mhy/mys.webp" />
            </template>
          </v-list-item>
          <v-list-item append-icon="mdi-account-plus" @click="addByCookie()">
            <v-list-item-title>手动添加</v-list-item-title>
            <v-list-item-subtitle>手动输入Cookie</v-list-item-subtitle>
          </v-list-item>
        </v-list>
      </v-menu>
    </template>
  </v-card>
  <ToGameLogin v-model="showLoginQr" @success="tryGetTokens" />
</template>
<script lang="ts" setup>
import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import ToGameLogin from "@comp/pageConfig/tco-gameLogin.vue";
import { useLoginFlow } from "@hooks/useLoginFlow.js";
import bbsReq from "@req/bbsReq.js";
import passportReq from "@req/passportReq.js";
import takumiReq from "@req/takumiReq.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import useUserStore from "@store/user.js";
import { maskUid, maskUidTail } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, shallowRef } from "vue";

const userStore = useUserStore();
const { uid, briefInfo, cookie, account } = storeToRefs(userStore);
const { showLoginQr, tryGetTokens, tryCaptchaLogin, tryCodeLogin, addByCookie } = useLoginFlow();

async function handleSwitchGameAccount(gameUid: string): Promise<void> {
  await userStore.switchGameAccount(gameUid);
}

const accounts = shallowRef<Array<TGApp.App.Account.User>>([]);
const gameAccounts = shallowRef<Array<TGApp.Sqlite.Account.Game>>([]);
const userInfo = computed<TGApp.App.Account.BriefInfo>(() => {
  if (uid.value) return briefInfo.value;
  return {
    nickname: "未登录",
    uid: "-1",
    desc: "请登录",
    avatar: "/UI/nav/lumine.webp",
  };
});

async function refreshUser(uid: string, full: boolean): Promise<boolean> {
  const account = await TSUserAccount.account.getAccount(uid);
  if (!account) {
    showSnackbar.warn(`未获取到${maskUid(uid)}账号数据，请重新登录!`);
    return false;
  }
  const ck = account.cookie;
  await showLoading.start("正在刷新用户信息", "正在验证 LToken");
  try {
    const verifyLTokenRes = await passportReq.lToken.verify(ck);
    if (verifyLTokenRes.retcode === 0) {
      await showLoading.update("验证 LToken 成功");
      showSnackbar.success("验证 LToken 成功");
      await TGLogger.Info("[tc-userBadge][refreshUser] 验证 LToken 成功");
    } else {
      await showLoading.update("验证 LToken 失败，将尝试重新获取 LToken");
      showSnackbar.error(`[${verifyLTokenRes.retcode}]${verifyLTokenRes.message}`);
      await TGLogger.Warn("[tc-userBadge][refreshUser] 验证 LToken 失败");
      await TGLogger.Warn(
        `[tc-userBadge][refreshUser] ${verifyLTokenRes.retcode}: ${verifyLTokenRes.message}`,
      );
      try {
        const ltokenRes = await passportReq.lToken.get(ck);
        if (ltokenRes.retcode === 0) {
          await showLoading.update("获取 LToken 成功");
          ck.ltoken_v2 = ltokenRes.data.ltoken_v2;
          await TGLogger.Info("[tc-userBadge][refreshUser] 获取 LToken 成功");
        } else {
          await showLoading.update("获取 LToken 失败");
          showSnackbar.error(`[${ltokenRes.retcode}]${ltokenRes.message}`);
          await TGLogger.Warn("[tc-userBadge][refreshUser] 获取 LToken 失败");
          await TGLogger.Warn(
            `[tc-userBadge][refreshUser] ${ltokenRes.retcode}: ${ltokenRes.message}`,
          );
        }
      } catch (e) {
        const errMsg = TGHttps.getErrMsg(e);
        await showLoading.update("获取 LToken 失败");
        showSnackbar.error(`获取 LToken 失败：${errMsg}`);
        await TGLogger.Error(`[tc-userBadge][refreshUser] 获取 LToken 异常：${errMsg}`);
      }
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.update("验证 LToken 失败");
    showSnackbar.error(`验证 LToken 失败：${errMsg}`);
    await TGLogger.Error(`[tc-userBadge][refreshUser] 验证 LToken 异常：${errMsg}`);
  }
  await showLoading.update("正在获取 CookieToken");
  try {
    const cookieTokenRes = await passportReq.cookieToken(ck);
    if (cookieTokenRes.retcode === 0) {
      await showLoading.update("获取 CookieToken 成功");
      ck.cookie_token_v2 = cookieTokenRes.data.cookie_token_v2;
      await TGLogger.Info("[tc-userBadge][refreshUser] 获取 CookieToken 成功");
    } else {
      await showLoading.update("获取 CookieToken 失败");
      showSnackbar.error(`[${cookieTokenRes.retcode}]${cookieTokenRes.message}`);
      await TGLogger.Warn("[tc-userBadge][refreshUser] 获取 CookieToken 失败");
      await TGLogger.Warn(
        `[tc-userBadge][refreshUser] ${cookieTokenRes.retcode}: ${cookieTokenRes.message}`,
      );
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.update("获取 CookieToken 失败");
    showSnackbar.error(`获取 CookieToken 失败：${errMsg}`);
    await TGLogger.Error(`[tc-userBadge][refreshUser] 获取 CookieToken 异常：${errMsg}`);
  }
  await showLoading.update("正在获取用户信息");
  try {
    const infoRes = await bbsReq.currentUserInfo(ck);
    if (infoRes.retcode !== 0) {
      await showLoading.update("获取用户信息失败");
      showSnackbar.error(`[${infoRes.retcode}]${infoRes.message}`);
      await TGLogger.Warn("[tc-userBadge][refreshUserInfo] 获取用户信息失败");
      await TGLogger.Warn(`[tc-userBadge][refreshUserInfo] ${infoRes.retcode}: ${infoRes.message}`);
    } else {
      await showLoading.update("获取用户信息成功");
      account.brief = {
        nickname: infoRes.data.user_info.nickname,
        uid: infoRes.data.user_info.uid,
        avatar: infoRes.data.user_info.avatar_url,
        desc: infoRes.data.user_info.introduce,
      };
      await TGLogger.Info("[tc-userBadge][refreshUserInfo] 获取用户信息成功");
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.update("获取用户信息失败");
    showSnackbar.error(`获取用户信息失败：${errMsg}`);
    await TGLogger.Error(`[tc-userBadge][refreshUserInfo] 获取用户信息异常：${errMsg}`);
  }
  try {
    await TSUserAccount.account.saveCookie(uid, ck, full ? account.brief : undefined);
  } catch {
    await showLoading.end();
    showSnackbar.error("保存账号信息失败，请确认账号仍在登录列表中");
    return false;
  }
  if (userStore.uid === uid) {
    userStore.cookie = ck;
    if (full) userStore.briefInfo = account.brief;
  }
  if (!full) {
    await showLoading.end();
    return true;
  }
  await showLoading.update("正在获取游戏账号信息");
  let accountRes: TGApp.BBS.Game.AccountResp | undefined;
  try {
    accountRes = await takumiReq.bind.gameRoles(ck);
    if (accountRes.retcode !== 0) {
      await showLoading.update("获取游戏账号信息失败");
      showSnackbar.error(`[${accountRes.retcode}] ${accountRes.message}`);
      await TGLogger.Warn("[tc-userBadge][refreshUserInfo] 获取账号信息失败");
      await TGLogger.Warn(
        `[tc-userBadge][refreshUserInfo] ${accountRes.retcode}: ${accountRes.message}`,
      );
    } else {
      await showLoading.update("获取游戏账号信息成功");
      await TGLogger.Info("[tc-userBadge][refreshUserInfo] 获取账号信息成功");
      await TSUserAccount.game.saveAccounts(account.uid, accountRes.data.list);
      if (userStore.uid === uid) await userStore.selectAccount(uid);
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.update("获取游戏账号信息失败");
    showSnackbar.error(`获取游戏账号信息失败：${errMsg}`);
    await TGLogger.Error(`[tc-userBadge][refreshUserInfo] 获取账号信息异常：${errMsg}`);
    await showLoading.end();
    return false;
  }
  await showLoading.end();
  return accountRes.retcode === 0;
}

async function loadAccount(ac: string): Promise<void> {
  if (uid.value && ac === uid.value) {
    showSnackbar.warn("该账户已经登录，无需切换");
    return;
  }
  if (!(await userStore.selectAccount(ac))) {
    showSnackbar.warn(`未找到${maskUid(ac)}的账号信息，请重新登录`);
    return;
  }
  if (!userStore.hasGameAccount) {
    showSnackbar.warn(`已切换到用户${maskUid(ac)}，未找到绑定的原神角色`);
    return;
  }
  showSnackbar.success(`成功切换到用户${maskUid(ac)}`);
}

async function confirmRefreshUser(ac: string): Promise<void> {
  const freshCheck = await showDialog.checkF({
    title: "确认刷新用户信息?",
    text: "将刷新用户Cookie跟游戏账号",
    cancelLabel: "仅刷新Cookie",
  });
  if (freshCheck === undefined) {
    showSnackbar.cancel("已取消刷新用户信息");
    return;
  }
  if (!(await refreshUser(ac, freshCheck))) return;
  if (uid.value === ac) {
    showSnackbar.success("成功刷新用户信息");
    return;
  }
  const switchCheck = await showDialog.check("是否切换用户？", `将切换到用户${ac}`);
  if (!switchCheck) return;
  await loadAccount(ac);
}

async function confirmCopyCookie(): Promise<void> {
  if (!cookie.value) {
    showSnackbar.warn("请先登录");
    return;
  }
  const ckText = TSUserAccount.account.copy(cookie.value);
  await navigator.clipboard.writeText(ckText);
  showSnackbar.success("已复制 Cookie");
}

async function showMenu(): Promise<void> {
  accounts.value = await TSUserAccount.account.getAllAccount();
}

async function showAccounts(): Promise<void> {
  if (!uid.value) {
    showSnackbar.warn("请先登录");
    return;
  }
  const accountsGet = await TSUserAccount.game.getAccount(uid.value);
  gameAccounts.value = accountsGet.filter((a) => a.gameBiz === "hk4e_cn");
  if (gameAccounts.value.length === 0) {
    showSnackbar.warn("未找到账户的游戏数据，请尝试刷新");
    return;
  }
}

async function clearUser(user: TGApp.App.Account.User): Promise<void> {
  const isCurrent = user.uid === uid.value;
  const delCheck = await showDialog.check(
    isCurrent ? "确认退出当前米社账号？" : "确认删除米社账号？",
    "将清除该米社账号的 Cookie 及游戏账号绑定；\n以游戏 UID 保存的战绩等数据会保留",
  );
  if (!delCheck) {
    showSnackbar.cancel(isCurrent ? "已取消退出" : "已取消删除米社账号");
    return;
  }
  await showLoading.start("正在清除米社账号", `正在清除米社账号${maskUid(user.uid)}`);
  const hasFallbackAccount = await userStore.removeAccount(user.uid);
  accounts.value = accounts.value.filter((accountItem) => accountItem.uid !== user.uid);
  if (isCurrent) {
    gameAccounts.value = hasFallbackAccount
      ? (await TSUserAccount.game.getAccount(uid.value!)).filter(
          (item) => item.gameBiz === "hk4e_cn",
        )
      : [];
  }
  await showLoading.end();
  const switchHint = isCurrent && hasFallbackAccount ? `，已切换至${briefInfo.value.nickname}` : "";
  showSnackbar.success(`${isCurrent ? "已退出米社账号" : "已删除米社账号"}${switchHint}`);
}
</script>
<style lang="scss" scoped>
@use "./badge";

.tcu-box {
  @include badge.surface(
    linear-gradient(150deg, #66bddfff, #296aa1ff 17%, #32689fff 50%, #5697caff),
    badge.$app-user-light,
    badge.$user-hutao-light
  );

  color: var(--tgc-white-1);

  :deep(.v-card-title) {
    font-family: var(--font-title);
    font-size: 18px;
    font-weight: normal;
    line-height: 24px;
  }

  :deep(.v-card-subtitle) {
    color: inherit;
    font-size: 12px;
    opacity: 1;
  }

  :deep(.v-card-text) {
    padding-top: 4px;
    padding-bottom: 8px;
    color: inherit;
    font-size: 13px;
    line-height: 18px;
  }
}

.tcu-btn {
  margin-left: 4px;
}

.menu-icon {
  width: 24px;
  height: 24px;
  border-radius: 4px;
}
</style>
