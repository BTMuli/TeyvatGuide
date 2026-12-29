/**
 * 用户信息模块
 * @since Beta v0.14.4
 */

import showSnackbar from "@comp/func/snackbar.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import { maskUid } from "@utils/display/TGUid.js";
import { defineStore } from "pinia";
import { computed, ref } from "vue";

function getEmptyBriefInfo(): TGApp.App.Account.BriefInfo {
  return { nickname: "", avatar: "", uid: "", desc: "" };
}

function getEmptyGameAccount(): TGApp.Sqlite.Account.Game {
  return {
    uid: "",
    gameBiz: "",
    gameUid: "",
    isChosen: 0,
    isOfficial: 0,
    level: "",
    nickname: "",
    region: "",
    regionName: "",
    updated: "",
  };
}

const useUserStore = defineStore("user", () => {
  const briefInfo = ref<TGApp.App.Account.BriefInfo>(getEmptyBriefInfo());
  const account = ref<TGApp.Sqlite.Account.Game>(getEmptyGameAccount());
  const uid = ref<string>();
  const cookie = ref<TGApp.App.Account.Cookie>();
  const isLogin = computed<boolean>(() => !!uid.value && !!cookie.value);
  const hasGameAccount = computed<boolean>(
    () =>
      isLogin.value &&
      account.value.uid === uid.value &&
      account.value.gameBiz === "hk4e_cn" &&
      !!account.value.gameUid,
  );
  let switchingGameAccount = false;

  /**
   * 一并切换米社身份和所属角色，避免无角色时沿用上个账号的游戏数据。
   * @since Beta v0.14.4
   * @param user - 已保存的米社账号，省略时退出
   * @param role - 该账号选中的原神角色
   */
  function setAccount(
    user?: Pick<TGApp.App.Account.User, "uid" | "brief" | "cookie">,
    role?: TGApp.Sqlite.Account.Game | false,
  ): void {
    uid.value = user?.uid;
    cookie.value = user?.cookie;
    briefInfo.value = user?.brief ?? getEmptyBriefInfo();
    account.value =
      role && user && role.uid === user.uid && role.gameBiz === "hk4e_cn"
        ? role
        : getEmptyGameAccount();
  }

  /**
   * 精确载入所选账号，等待期间若已切换身份则不覆盖新状态。
   * @since Beta v0.14.4
   * @param targetUid - 要切换到的米社 UID
   * @returns 是否成功载入
   */
  async function selectAccount(targetUid: string): Promise<boolean> {
    const sourceCookie = cookie.value;
    const user = await TSUserAccount.account.getAccount(targetUid);
    if (!user) return false;
    const role = await TSUserAccount.game.getCurAccount(targetUid);
    if (cookie.value !== sourceCookie) return false;
    setAccount(user, role);
    return true;
  }

  /**
   * 切换当前账号的游戏账户
   * @since Beta v0.14.4
   * @param uidG - 目标游戏 UID
   * @param targetUser - 可选的目标米游社用户
   * @returns 是否切换成功
   */
  async function switchGameAccount(
    uidG: string,
    targetUser?: TGApp.App.Account.User,
  ): Promise<boolean> {
    if (switchingGameAccount) return false;
    switchingGameAccount = true;
    try {
      const sourceUid = uid.value;
      const sourceCookie = cookie.value;
      const targetUid = targetUser?.uid ?? uid.value;
      if (!targetUid) {
        showSnackbar.warn("未找到登录用户");
        return false;
      }
      if (targetUid === uid.value && uidG === account.value.gameUid) {
        showSnackbar.warn("该账户已经选中");
        return false;
      }
      const gameAccounts = await TSUserAccount.game.getAccount(targetUid);
      const accountFind = gameAccounts.find(
        (gameAccount) => gameAccount.gameUid === uidG && gameAccount.gameBiz === "hk4e_cn",
      );
      if (!accountFind) {
        showSnackbar.warn("未找到账户绑定的游戏账户");
        return false;
      }
      if (uid.value !== sourceUid || cookie.value !== sourceCookie) return false;
      await TSUserAccount.game.switchAccount(targetUid, uidG);
      if (uid.value !== sourceUid || cookie.value !== sourceCookie) return false;
      const role: TGApp.Sqlite.Account.Game = { ...accountFind, isChosen: 1 };
      if (targetUser) setAccount(targetUser, role);
      else account.value = role;
      showSnackbar.success(`成功切换游戏账户为${maskUid(uidG)}`);
      return true;
    } finally {
      switchingGameAccount = false;
    }
  }

  /**
   * 从本地恢复账号和选中角色，未绑定原神角色也可使用米社功能。
   * @since Beta v0.14.4
   * @param preferredUid - 优先恢复的米社 UID
   * @returns 是否恢复了可用账号
   */
  async function restoreAccount(preferredUid?: string): Promise<boolean> {
    const sourceCookie = cookie.value;
    const savedAccount = await TSUserAccount.account.getRestorableAccount(preferredUid);
    const gameAccount = savedAccount && (await TSUserAccount.game.getCurAccount(savedAccount.uid));
    if (cookie.value !== sourceCookie) return isLogin.value;
    setAccount(savedAccount || undefined, gameAccount);
    return isLogin.value;
  }

  /**
   * 删除指定账号，退出当前账号时尝试切换到其他已保存的账号。
   * @since Beta v0.14.4
   * @param accountUid - 待删除的米社 UID
   * @returns 是否仍有当前账号
   */
  async function removeAccount(accountUid: string): Promise<boolean> {
    await TSUserAccount.account.deleteAccount(accountUid);
    if (uid.value !== accountUid) return isLogin.value;
    try {
      return await restoreAccount();
    } catch (error) {
      if (uid.value === accountUid) setAccount();
      throw error;
    }
  }

  return {
    uid,
    cookie,
    briefInfo,
    account,
    isLogin,
    hasGameAccount,
    setAccount,
    selectAccount,
    restoreAccount,
    removeAccount,
    switchGameAccount,
  };
});

export default useUserStore;
