/**
 * WebDAV 同步向导的系统凭据会话与保存操作。
 * @since Beta v0.14.2
 */

import showSnackbar from "@comp/func/snackbar.js";
import { invoke } from "@tauri-apps/api/core";
import { describeWebdavFailure, webdavErrorCode } from "@utils/sync/webdav.js";
import { onBeforeUnmount } from "vue";

import type { SyncConnection, SyncConnectionArgs, WebdavSyncState } from "./useWebdavSyncState.js";

/**
 * 创建 WebDAV 系统凭据操作。
 * @since Beta v0.14.2
 * @param state - 同步向导响应式状态
 * @returns 凭据会话、状态查询和保存入口
 */
export function createWebdavSyncCredentials(state: WebdavSyncState) {
  const {
    visible,
    pendingCredentialSave,
    credentialStatus,
    credentialSession,
    busy,
    canSaveCredential,
    credentialToggleDisabled,
    isSavedCredentialMatch,
    connectionTestState,
    panelVersion,
    endpointVersion,
    credentialSessionVersion,
    latestStatusRequest,
  } = state;

  /**
   * 判断异步结果是否仍属于当前打开的同步面板。
   * @since Beta v0.14.2
   * @param version - 请求开始时的面板版本
   * @returns 是否仍属于当前面板
   */
  function isCurrentPanel(version: number): boolean {
    return visible.value && version === panelVersion.value;
  }

  /**
   * 判断异步结果是否仍属于当前连接端点。
   * @since Beta v0.14.2
   * @param panelAtStart - 请求开始时的面板版本
   * @param endpointAtStart - 请求开始时的端点版本
   * @returns 是否仍属于当前端点
   */
  function isCurrentEndpoint(panelAtStart: number, endpointAtStart: number): boolean {
    return isCurrentPanel(panelAtStart) && endpointVersion.value === endpointAtStart;
  }

  /**
   * 使当前系统凭据会话失效并通知后端回收。
   * @since Beta v0.14.2
   */
  function closeCredentialSession(): void {
    credentialSessionVersion.value += 1;
    const sessionId = credentialSession.value;
    credentialSession.value = null;
    if (sessionId !== null) {
      void invoke<void>("plugin:record-sync|end_credential_session", { sessionId }).catch(() => {});
    }
  }

  /**
   * 使用短生命周期系统凭据会话执行同步命令。
   * @since Beta v0.14.2
   * @param command - 后端命令名
   * @param args - 命令参数
   * @param retryExpiredSession - 会话失效时是否重试一次
   * @returns 后端命令结果
   */
  async function invokeWithCredentialSession<T>(
    command: string,
    args: SyncConnectionArgs,
    retryExpiredSession: boolean = true,
  ): Promise<T> {
    if (args.connection.password !== null) return invoke<T>(command, args);
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const sessionAtStart = credentialSessionVersion.value;
    if (credentialSession.value === null) {
      let sessionId: string | null = null;
      try {
        sessionId = await invoke<string>("plugin:record-sync|begin_credential_session");
      } catch {
        // 老版本或不可用的会话入口仍可走原生密码读取。
      }
      if (
        !isCurrentEndpoint(panelAtStart, endpointAtStart) ||
        sessionAtStart !== credentialSessionVersion.value
      ) {
        if (sessionId !== null) {
          void invoke<void>("plugin:record-sync|end_credential_session", { sessionId }).catch(
            () => {},
          );
        }
        throw new Error("credential-session-ended");
      }
      credentialSession.value = sessionId;
    }
    if (!isCurrentEndpoint(panelAtStart, endpointAtStart))
      throw new Error("credential-session-ended");
    try {
      const sessionId = credentialSession.value;
      return await invoke<T>(command, {
        ...args,
        connection:
          sessionId === null
            ? args.connection
            : { ...args.connection, credentialSession: sessionId },
      });
    } catch (error) {
      if (
        webdavErrorCode(error) === "WEBDAV_CREDENTIAL_SESSION" &&
        isCurrentEndpoint(panelAtStart, endpointAtStart)
      ) {
        closeCredentialSession();
        if (retryExpiredSession) return invokeWithCredentialSession<T>(command, args, false);
      }
      throw error;
    }
  }

  onBeforeUnmount(closeCredentialSession);

  /**
   * 读取系统凭据状态并丢弃过期响应。
   * @since Beta v0.14.2
   */
  async function refreshCredentialStatus(): Promise<void> {
    if (!visible.value) return;
    const version = panelVersion.value;
    const request = ++latestStatusRequest.value;
    credentialStatus.value = undefined;
    let status: WebdavSyncState["credentialStatus"]["value"] = null;
    try {
      status = await invoke<WebdavSyncState["credentialStatus"]["value"]>(
        "plugin:record-sync|credential_status",
      );
    } catch {
      // 手动输入不依赖凭据状态。
    }
    if (isCurrentPanel(version) && request === latestStatusRequest.value)
      credentialStatus.value = status;
  }

  /**
   * 更新本机凭据保存勾选状态。
   * @since Beta v0.14.2
   * @param next - 复选框的新值
   */
  function setCredentialRemembered(next: boolean | null): void {
    if (credentialToggleDisabled.value) return;
    if (next === true) {
      pendingCredentialSave.value = true;
    } else if (next === false) {
      pendingCredentialSave.value = false;
      if (isSavedCredentialMatch.value) void forgetCredential();
    }
  }

  /**
   * 进入目录步骤前保存当前配置的密码；失败时保留输入和勾选。
   * @since Beta v0.14.2
   */
  async function saveCredential(
    connection: SyncConnection,
    panelAtStart: number,
    endpointAtStart: number,
  ): Promise<boolean> {
    if (!isCurrentEndpoint(panelAtStart, endpointAtStart)) return false;
    if (!canSaveCredential.value || connection.password === null) {
      showSnackbar.error("当前密码无法保存，请检查密码或取消勾选后继续。");
      return false;
    }
    try {
      closeCredentialSession();
      await invoke<void>("plugin:record-sync|save_credential", {
        address: connection.address,
        username: connection.username,
        password: connection.password,
        unsafeHttp: connection.unsafeHttp,
      });
      if (!isCurrentEndpoint(panelAtStart, endpointAtStart)) return false;
      pendingCredentialSave.value = false;
      return true;
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
        showSnackbar.error(describeWebdavFailure(error, "未能记住密码，请重试或取消勾选后继续。"));
      }
      return false;
    } finally {
      await refreshCredentialStatus();
    }
  }

  /**
   * 删除本机已保存的 WebDAV 凭据。
   * @since Beta v0.14.2
   */
  async function forgetCredential(): Promise<void> {
    if (!visible.value || busy.value || !state.hasSavedCredential.value) return;
    const version = panelVersion.value;
    state.busyOperation.value = "forget";
    try {
      closeCredentialSession();
      await invoke<void>("plugin:record-sync|forget_credential");
      if (isCurrentPanel(version)) {
        connectionTestState.value = "idle";
        showSnackbar.success("已忘记本机保存的密码。");
      }
    } catch (error) {
      if (isCurrentPanel(version)) {
        showSnackbar.error(describeWebdavFailure(error, "未能忘记本机密码，请重试。"));
      }
    } finally {
      void refreshCredentialStatus();
      state.busyOperation.value = null;
    }
  }

  return {
    isCurrentPanel,
    isCurrentEndpoint,
    closeCredentialSession,
    invokeWithCredentialSession,
    refreshCredentialStatus,
    setCredentialRemembered,
    saveCredential,
    forgetCredential,
  };
}

/** WebDAV 同步系统凭据操作协议。 @since Beta v0.14.2 */
export type WebdavSyncCredentials = ReturnType<typeof createWebdavSyncCredentials>;
