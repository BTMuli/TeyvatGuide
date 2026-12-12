/**
 * WebDAV 同步向导的组合式上下文与生命周期编排。
 * @since Beta v0.14.2
 */

import { inject, provide, watch } from "vue";
import type { InjectionKey, Ref } from "vue";

import type { WebdavSyncActions } from "./useWebdavSyncActions.js";
import { createWebdavSyncActions } from "./useWebdavSyncActions.js";
import { createWebdavSyncState, type WebdavSyncState } from "./useWebdavSyncState.js";

/** WebDAV 同步向导的共享上下文。 @since Beta v0.14.2 */
export type WebdavSyncContext = WebdavSyncState & WebdavSyncActions;

const webdavSyncKey: InjectionKey<WebdavSyncContext> = Symbol("webdav-sync");

/**
 * 创建并编排 WebDAV 同步向导。
 * @since Beta v0.14.2
 * @param visible - 浮层可见状态
 * @returns 同步状态、派生条件和操作入口
 */
export function useWebdavSync(visible: Ref<boolean>): WebdavSyncContext {
  const state = createWebdavSyncState(visible);
  const actions = createWebdavSyncActions(state);
  const context: WebdavSyncContext = { ...state, ...actions };
  registerWatchers(context);
  return context;
}

/**
 * 提供当前 WebDAV 同步向导上下文。
 * @since Beta v0.14.2
 * @param context - 同步向导上下文
 */
export function provideWebdavSync(context: WebdavSyncContext): void {
  provide(webdavSyncKey, context);
}

/**
 * 获取当前 WebDAV 同步向导上下文。
 * @since Beta v0.14.2
 * @returns 同步向导上下文
 */
export function useWebdavSyncContext(): WebdavSyncContext {
  const context = inject(webdavSyncKey);
  if (context === undefined) throw new Error("WebDAV 同步子组件必须位于同步向导中");
  return context;
}

/**
 * 按原向导顺序注册状态失效与异步请求保护监听。
 * @since Beta v0.14.2
 * @param context - 同步向导上下文
 */
function registerWatchers(context: WebdavSyncContext): void {
  const {
    appStore,
    visible,
    serverAddress,
    username,
    password,
    unsafeHttp,
    connectionTestState,
    pullError,
    pullStats,
    selectedAdoptionTypes,
    conflictDecisions,
    setView,
    pendingCredentialSave,
    directoryListing,
    browseError,
    historyId,
    historyVersion,
    endpointVersion,
    panelVersion,
    credentialStatus,
    resetResult,
    refreshCredentialStatus,
    closeCredentialSession,
    invalidateDirectoryScan,
  } = context;

  watch(
    [serverAddress, username, password, unsafeHttp, () => appStore.useProxy, visible],
    () => {
      connectionTestState.value = "idle";
    },
    { flush: "sync" },
  );

  watch(
    pullStats,
    () => {
      selectedAdoptionTypes.value = [];
      conflictDecisions.value = {};
    },
    { flush: "sync" },
  );

  watch(
    visible,
    (isVisible, _previousValue, onCleanup) => {
      onCleanup(() => {
        panelVersion.value += 1;
      });
      if (isVisible) {
        setView("connection");
        void refreshCredentialStatus();
        return;
      }
      closeCredentialSession();
      credentialStatus.value = undefined;
      password.value = "";
      pendingCredentialSave.value = false;
      invalidateDirectoryScan();
      directoryListing.value = null;
      browseError.value = "";
      unsafeHttp.value = false;
      resetResult();
    },
    { immediate: true, flush: "sync" },
  );

  watch(
    [serverAddress, username],
    ([currentAddress], [previousAddress]) => {
      closeCredentialSession();
      endpointVersion.value += 1;
      resetResult();
      // 地址或账号改变后，手输密码不能用于新的连接。
      password.value = "";
      pendingCredentialSave.value = false;
      invalidateDirectoryScan();
      directoryListing.value = null;
      if (currentAddress !== previousAddress) unsafeHttp.value = false;
    },
    { flush: "sync" },
  );

  watch(
    context.directory,
    () => {
      endpointVersion.value += 1;
      directoryListing.value = null;
      browseError.value = "";
      resetResult();
      invalidateDirectoryScan();
      // 编辑目录时保留当前向导中的手输密码。
    },
    { flush: "sync" },
  );

  watch(
    [password, unsafeHttp, () => appStore.useProxy],
    () => {
      const limit = credentialStatus.value?.maxPasswordBytes;
      if (limit !== undefined && context.passwordBytes.value > limit) {
        pendingCredentialSave.value = false;
      }
      closeCredentialSession();
      endpointVersion.value += 1;
      invalidateDirectoryScan();
      resetResult();
    },
    { flush: "sync" },
  );

  watch(
    historyId,
    () => {
      historyVersion.value += 1;
      // 编辑历史 ID 只使拉取结果失效，保留待核对的上传快照。
      pullStats.value = null;
      pullError.value = "";
    },
    { flush: "sync" },
  );
}
