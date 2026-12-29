/**
 * 用户信息模块
 * @since Beta v0.14.4
 */

import showSnackbar from "@comp/func/snackbar.js";
import TSUserAccount from "@Sqlm/userAccount.js";
import { normalizeAccountCookie } from "@utils/account/accountCookie.js";
import { maskUid } from "@utils/display/TGUid.js";
import { defineStore } from "pinia";
import { ref } from "vue";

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

const useUserStore = defineStore(
  "user",
  () => {
    const briefInfo = ref<TGApp.App.Account.BriefInfo>(getEmptyBriefInfo());
    const account = ref<TGApp.Sqlite.Account.Game>(getEmptyGameAccount());
    const uid = ref<string>();
    const cookie = ref<TGApp.App.Account.Cookie>();
    let switchingGameAccount = false;

    /**
     * 切换当前账号的游戏账户
     * @since Beta v0.14.1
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
        uid.value = targetUid;
        if (targetUser !== undefined) {
          briefInfo.value = targetUser.brief;
          cookie.value = targetUser.cookie;
        }
        account.value = { ...accountFind, isChosen: 1 };
        showSnackbar.success(`成功切换游戏账户为${maskUid(uidG)}`);
        return true;
      } finally {
        switchingGameAccount = false;
      }
    }

    function clearLoginState(): void {
      uid.value = undefined;
      cookie.value = undefined;
      briefInfo.value = getEmptyBriefInfo();
      account.value = getEmptyGameAccount();
    }

    /**
     * 从本地恢复账号和选中角色，缺少绑定时只清空当前状态，保留已保存的凭据。
     * @since Beta v0.14.4
     * @param preferredUid - 优先恢复的米社 UID
     * @returns 是否恢复了可用账号
     */
    async function restoreAccount(preferredUid?: string): Promise<boolean> {
      const savedAccount = await TSUserAccount.account.getRestorableAccount(preferredUid);
      const gameAccount =
        savedAccount && (await TSUserAccount.game.getCurAccount(savedAccount.uid));
      if (!savedAccount || !gameAccount) {
        clearLoginState();
        return false;
      }
      uid.value = savedAccount.uid;
      cookie.value = savedAccount.cookie;
      briefInfo.value = savedAccount.brief;
      account.value = gameAccount;
      return true;
    }

    /**
     * 删除指定账号，退出当前账号时尝试切换到其他已保存的账号。
     * @since Beta v0.14.4
     * @param accountUid - 待删除的米社 UID
     * @returns 是否仍有当前账号
     */
    async function removeAccount(accountUid: string): Promise<boolean> {
      const isCurrent = uid.value === accountUid;
      await TSUserAccount.account.deleteAccount(accountUid);
      if (!isCurrent) return uid.value !== undefined;
      return await restoreAccount();
    }

    return {
      uid,
      cookie,
      briefInfo,
      account,
      restoreAccount,
      removeAccount,
      switchGameAccount,
    };
  },
  {
    persist: [
      {
        key: "curAccount",
        storage: window.localStorage,
        pick: ["uid", "briefInfo", "cookie", "account"],
        afterHydrate: ({ store }) => {
          if (!store.cookie) return;
          store.cookie = normalizeAccountCookie(store.cookie);
          store.$persist();
        },
      },
    ],
  },
);

export default useUserStore;
