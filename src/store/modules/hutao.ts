/**
 * 胡桃账号
 * @since Beta v0.14.2
 */

import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import {
  cancelDesktopLogin,
  desktopError,
  desktopRequest,
  exchangeDesktop,
  HUTAO_DELETE_ENABLED,
  retrySeconds,
} from "@Hutao/request/desktop.js";
import type { DesktopResource } from "@Hutao/request/desktop.js";
import ProfileReq from "@Hutao/request/desktopProfileReq.js";
import { validEmail } from "@utils/common/toolFunc.js";
import { defineStore } from "pinia";
import { computed, ref } from "vue";

const useHutaoStore = defineStore(
  "hutao",
  () => {
    // 无此标记的旧缓存不能作为桌面授权凭据使用。
    const loginMethod = ref<"desktop">();
    const isLogin = ref<boolean>(false);
    const needsReauth = ref<boolean>(false);
    const userName = ref<string>();
    const profile = ref<TGApp.Plugins.Hutao.Account.Profile>();
    const accessToken = ref<string>();
    const refreshToken = ref<string>();
    const accessExpire = ref<number>(0);
    const retryAt = ref<number>(0);
    const authorizing = ref<boolean>(false);
    const busy = ref<boolean>(false);
    const canDelete = ref<boolean>(false);
    // null 表示当前服务端尚未提供资格查询，提交时由上传接口判断。
    const canUpload = ref<boolean | null>();
    const rewardEmail = ref<string>("");
    const maskedRewardEmail = computed<string>(() => {
      const email = rewardEmail.value;
      return email ? email.slice(0, 1) + "***" + email.slice(email.indexOf("@")) : "";
    });
    const sessionId = ref<number>(0);
    let refreshing: Promise<void> | undefined;
    let loginAttempt = 0;

    /**
     * 更新桌面令牌和本次实际授予的权限。
     * @since Beta v0.14.2
     * @param tokens - 登录或续期响应
     */
    function setTokens(tokens: TGApp.Plugins.Hutao.Account.LoginRes): void {
      accessToken.value = tokens.AccessToken;
      refreshToken.value = tokens.RefreshToken;
      accessExpire.value = Date.now() + tokens.ExpiresIn * 1000;
      canDelete.value = tokens.CanDelete;
      retryAt.value = 0;
    }

    /**
     * 退出或替换账号时丢弃之前的上传资格和奖励邮箱。
     * @since Beta v0.14.2
     */
    function logout(): void {
      sessionId.value++;
      refreshing = undefined;
      isLogin.value = false;
      loginMethod.value = undefined;
      userName.value = undefined;
      profile.value = undefined;
      accessToken.value = undefined;
      refreshToken.value = undefined;
      accessExpire.value = 0;
      retryAt.value = 0;
      canUpload.value = undefined;
      canDelete.value = false;
      rewardEmail.value = "";
      useHutaoStore().$persist();
    }

    /**
     * Pinia 持久化插件会捕获存储异常，续期前后需回读同一缓存确认写入。
     * @since Beta v0.14.2
     * @returns 当前浏览器会话的凭据和续期状态是否已保存
     */
    function persistDesktopTokens(): boolean {
      const store = useHutaoStore();
      try {
        store.$persist();
        const raw = window.localStorage.getItem(store.$id);
        if (!raw) return false;
        const saved: unknown = JSON.parse(raw);
        return (
          typeof saved === "object" &&
          saved !== null &&
          "loginMethod" in saved &&
          saved.loginMethod === "desktop" &&
          "accessToken" in saved &&
          saved.accessToken === accessToken.value &&
          "accessExpire" in saved &&
          saved.accessExpire === accessExpire.value &&
          "retryAt" in saved &&
          saved.retryAt === retryAt.value &&
          ("refreshToken" in saved ? saved.refreshToken : undefined) === refreshToken.value
        );
      } catch {
        return false;
      }
    }

    /**
     * 单次刷新令牌在提交前从缓存移除，仅在明确限流时恢复。
     * @since Beta v0.14.2
     * @param id - 发起请求的会话
     */
    async function rotateDesktopToken(id: number): Promise<void> {
      const remaining = retryAt.value - Date.now();
      if (remaining > 0) throw desktopError(`HUTAO_RETRY:${Math.ceil(remaining / 1000)}`);
      const token = refreshToken.value;
      if (!token) throw new Error("请重新登录胡桃云");
      refreshToken.value = undefined;
      accessExpire.value = 0;
      if (!persistDesktopTokens()) {
        // 尚未发出请求，可以在存储恢复后使用原令牌重试。
        refreshToken.value = token;
        throw new Error("无法更新胡桃云登录缓存，已暂停续期，请检查本地存储后重试");
      }
      let limited: Error | undefined;
      try {
        const next = await exchangeDesktop(token);
        if (id !== sessionId.value) return;
        setTokens(next);
      } catch (error) {
        if (id !== sessionId.value) throw desktopError(error);
        const seconds = retrySeconds(error);
        if (seconds === undefined) {
          logout();
          throw desktopError(error);
        }
        refreshToken.value = token;
        retryAt.value = Date.now() + seconds * 1000;
        limited = desktopError(error);
      }
      if (!persistDesktopTokens()) {
        logout();
        throw new Error("无法保存胡桃云续期结果，请检查本地存储后重新登录");
      }
      if (limited) throw limited;
    }

    /**
     * 同一会话串行续期，并发请求遇到旧令牌失效时复用新令牌。
     * @since Beta v0.14.2
     * @param rejected - 资源接口拒绝的旧令牌
     * @returns 当前会话的有效访问令牌
     */
    async function ensureDesktopToken(rejected?: string): Promise<string> {
      if (!isLogin.value) throw new Error("请先使用浏览器授权");
      const id = sessionId.value;
      if (
        !refreshing &&
        (accessExpire.value <= Date.now() + 30000 || accessToken.value === rejected)
      ) {
        refreshing = rotateDesktopToken(id).finally(() => {
          if (id === sessionId.value) refreshing = undefined;
        });
      }
      await refreshing;
      if (id !== sessionId.value || !accessToken.value) throw new Error("胡桃云账号已变更");
      return accessToken.value;
    }

    /**
     * 对浏览器授权的资源请求处理一次 401 续期重试。
     * @since Beta v0.14.2
     * @param request - 资源操作
     * @returns 资源响应
     */
    async function requestDesktop<T>(request: DesktopResource): Promise<T> {
      const id = sessionId.value;
      let token = await ensureDesktopToken();
      for (let attempt = 0; ; attempt++) {
        if (id !== sessionId.value) throw new Error("胡桃云账号已变更");
        if (request.action === "delete" && (!HUTAO_DELETE_ENABLED || !canDelete.value)) {
          throw new Error("尚未获得胡桃云删除权限");
        }
        try {
          const result = await desktopRequest<T>(request, token);
          if (id !== sessionId.value) throw new Error("胡桃云账号已变更");
          return result;
        } catch (error) {
          if (
            typeof error !== "string" ||
            !error.startsWith("HUTAO_REAUTH:") ||
            id !== sessionId.value
          ) {
            throw desktopError(error);
          }
          if (attempt > 0) {
            if (token === accessToken.value) logout();
            throw desktopError(error);
          }
          token = await ensureDesktopToken(token);
        }
      }
    }

    /**
     * 旧版服务缺少资格接口时不拦截上传，其他错误交给调用方处理。
     * @since Beta v0.14.2
     * @returns 当前账号的上传资格，未提供此接口时返回 undefined
     */
    async function checkDesktopUpload(): Promise<boolean | undefined> {
      const id = sessionId.value;
      const status = await requestDesktop<unknown>({ action: "uploadStatus" });
      if (id !== sessionId.value) throw new Error("胡桃云账号已变更");
      if (status === null) {
        canUpload.value = null;
        return undefined;
      }
      if (
        !status ||
        typeof status !== "object" ||
        !("canUpload" in status) ||
        typeof status.canUpload !== "boolean"
      ) {
        throw new Error("胡桃云上传资格响应格式无效");
      }
      canUpload.value = status.canUpload;
      return status.canUpload;
    }

    /**
     * 刷新账号标识与上传资格。
     * @since Beta v0.14.2
     */
    async function tryRefreshInfo(): Promise<void> {
      if (busy.value || !isLogin.value) return;
      busy.value = true;
      const id = sessionId.value;
      try {
        const sub = await requestDesktop<string>({ action: "me" });
        if (id !== sessionId.value) return;
        let accountProfile: TGApp.Plugins.Hutao.Account.Profile | undefined;
        try {
          accountProfile = await ProfileReq.read();
        } catch (error) {
          if (id !== sessionId.value) return;
          showSnackbar.error(desktopError(error).message);
        }
        if (id !== sessionId.value) return;
        profile.value = accountProfile;
        userName.value =
          accountProfile?.email?.trim() || `通行证 · ${sub.slice(0, 6)}…${sub.slice(-4)}`;
        canUpload.value = undefined;
        await checkDesktopUpload();
      } catch (error) {
        showSnackbar.error(desktopError(error).message);
      } finally {
        busy.value = false;
      }
    }

    /**
     * 仅在浏览器授权成功后替换会话，扩权时必须核对完整账号标识。
     * @since Beta v0.14.2
     * @param allowDelete - 是否为当前账号追加删除权限
     * @returns 是否成功建立所请求的会话
     */
    async function loginDesktop(allowDelete: boolean): Promise<boolean> {
      if (busy.value || authorizing.value) return false;
      const id = sessionId.value;
      const attempt = ++loginAttempt;
      authorizing.value = true;
      try {
        const session = await exchangeDesktop(undefined, allowDelete);
        if (attempt !== loginAttempt || id !== sessionId.value) return false;
        if (allowDelete) {
          if (!session.CanDelete) throw new Error("胡桃云未授予删除权限");
          const current = await requestDesktop<string>({ action: "me" });
          const next = await desktopRequest<string>({ action: "me" }, session.AccessToken);
          if (attempt !== loginAttempt || id !== sessionId.value) return false;
          if (current !== next) throw new Error("授权账号与当前胡桃通行证不一致，请重新授权");
        } else {
          rewardEmail.value = "";
          userName.value = "胡桃通行证";
          profile.value = undefined;
        }
        sessionId.value++;
        refreshing = undefined;
        loginMethod.value = "desktop";
        isLogin.value = true;
        needsReauth.value = false;
        canUpload.value = undefined;
        setTokens(session);
        if (!persistDesktopTokens()) {
          logout();
          throw new Error("无法保存胡桃云授权，请检查本地存储后重新登录");
        }
      } catch (error) {
        if (attempt !== loginAttempt) return false;
        if (error === "已取消胡桃云授权") showSnackbar.cancel(error);
        else showSnackbar.error(desktopError(error).message);
        return false;
      } finally {
        if (attempt === loginAttempt) authorizing.value = false;
      }
      const active = sessionId.value;
      await tryRefreshInfo();
      return active === sessionId.value && isLogin.value;
    }

    /**
     * 发起普通授权，切换通行证前提示将清除奖励邮箱。
     * @since Beta v0.14.2
     */
    async function tryLogin(): Promise<void> {
      if (
        isLogin.value &&
        !(await showDialog.check(
          "重新授权胡桃云？",
          rewardEmail.value ? "授权成功后需要重新设置深渊奖励邮箱。" : undefined,
        ))
      )
        return;
      await loginDesktop(false);
    }

    /**
     * 用户主动删除时才为当前通行证请求删除权限。
     * @since Beta v0.14.2
     * @returns 是否已获得删除权限
     */
    async function authorizeDelete(): Promise<boolean> {
      if (!HUTAO_DELETE_ENABLED || !isLogin.value || busy.value || authorizing.value) return false;
      if (canDelete.value) return true;
      const id = sessionId.value;
      const confirmed = await showDialog.checkF({
        title: "授权删除云端祈愿记录？",
        text: "请在浏览器中选择当前胡桃通行证。授权后仍需选择 UID 并确认删除。",
        confirmLabel: "前往授权",
      });
      if (!confirmed || id !== sessionId.value) return false;
      return (await loginDesktop(true)) && canDelete.value;
    }

    /**
     * 先使本次登录失效，回调已到达时也不接收后续换码结果。
     * @since Beta v0.14.2
     */
    async function cancelLogin(): Promise<void> {
      if (!authorizing.value) return;
      const cancellation = ++loginAttempt;
      showSnackbar.cancel("已取消胡桃云授权");
      try {
        await cancelDesktopLogin();
      } catch (error) {
        showSnackbar.error(desktopError(error).message);
      } finally {
        if (cancellation === loginAttempt) authorizing.value = false;
      }
    }

    /**
     * 单独设置深渊奖励邮箱，不从登录信息推断或沿用旧账号邮箱。
     * @since Beta v0.14.2
     */
    async function editRewardEmail(): Promise<void> {
      if (!isLogin.value) return;
      const id = sessionId.value;
      const input = await showDialog.inputF({
        title: "深渊奖励邮箱",
        text: "请填写胡桃通行证绑定的邮箱，留空可清除。",
        input: rewardEmail.value,
        type: "email",
        confirmLabel: "保存",
      });
      if (id !== sessionId.value || typeof input !== "string") return;
      const email = input.trim();
      if (email && !validEmail(email)) {
        showSnackbar.warn("请输入有效的胡桃通行证邮箱");
        return;
      }
      rewardEmail.value = email;
    }

    /**
     * 进入首页和设置页时按需恢复授权信息。
     * @since Beta v0.14.2
     */
    async function tryAutoRefresh(): Promise<void> {
      if (
        isLogin.value &&
        (canUpload.value === undefined || accessExpire.value <= Date.now() + 30000)
      ) {
        await tryRefreshInfo();
      }
    }

    return {
      loginMethod,
      isLogin,
      needsReauth,
      userName,
      profile,
      accessToken,
      refreshToken,
      accessExpire,
      retryAt,
      authorizing,
      busy,
      canUpload,
      canDelete,
      sessionId,
      rewardEmail,
      maskedRewardEmail,
      tryLogin,
      authorizeDelete,
      cancelLogin,
      logout,
      editRewardEmail,
      requestDesktop,
      checkDesktopUpload,
      tryRefreshInfo,
      tryAutoRefresh,
    };
  },
  {
    persist: {
      pick: [
        "loginMethod",
        "isLogin",
        "userName",
        "accessToken",
        "refreshToken",
        "accessExpire",
        "retryAt",
        "canDelete",
        "rewardEmail",
      ],
      afterHydrate: ({ store }) => {
        if (
          store.loginMethod !== "desktop" ||
          !store.isLogin ||
          !store.refreshToken ||
          !store.accessToken ||
          !Number.isFinite(store.accessExpire)
        ) {
          store.needsReauth = store.isLogin;
          store.logout();
          return;
        }
        if (typeof store.rewardEmail !== "string" || !validEmail(store.rewardEmail))
          store.rewardEmail = "";
      },
    },
  },
);

export default useHutaoStore;
