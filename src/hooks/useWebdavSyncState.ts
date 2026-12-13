/**
 * WebDAV 同步向导的响应式状态与派生条件。
 * @since Beta v0.14.2
 */

import useAppStore from "@store/app.js";
import { maskUidTail } from "@utils/display/TGUid.js";
import { createConflictSelection } from "@utils/sync/conflicts.js";
import {
  composeWebdavEndpoint,
  hasControlChars,
  isAddressInScope,
  isValidUsername,
  parseBaseAddress,
  parseDirectory,
} from "@utils/sync/webdav.js";
import { computed, ref, shallowRef, useId } from "vue";
import type { Ref } from "vue";

/** 手动同步的操作方向。 @since Beta v0.14.2 */
export type SyncOperation = TGApp.App.RecordSync.SyncOperation;

/** 同步向导的步骤编号。 @since Beta v0.14.2 */
export type SyncStep = TGApp.App.RecordSync.SyncStep;

/** 同步向导当前唯一的视图状态。 @since Beta v0.14.2 */
type SyncView = "connection" | "directory" | "operations" | "history" | "result" | "conflicts";

/** 同步向导当前进行中的操作。 @since Beta v0.14.2 */
export type SyncBusyOperation = TGApp.App.RecordSync.SyncBusyOperation;

/** 只读目录列表。 @since Beta v0.14.2 */
export type SyncDirectoryListing = TGApp.App.RecordSync.SyncDirectoryListing;

/** 目录扫描的可用操作与已验证的当前快照。 @since Beta v0.14.2 */
export type SyncDirectoryScan = TGApp.App.RecordSync.SyncDirectoryScan;

/** WebDAV 地址与目录合成后的目标。 @since Beta v0.14.2 */
export type ComposedEndpoint = TGApp.App.RecordSync.ComposedEndpoint;

/** WebDAV 地址与账号。 @since Beta v0.14.2 */
export type SyncEndpoint = TGApp.App.RecordSync.SyncEndpoint;

/** WebDAV 地址、账号和协议。 @since Beta v0.14.2 */
export type SyncSettings = TGApp.App.RecordSync.SyncSettings;

/** 传递给同步命令的连接信息。 @since Beta v0.14.2 */
export type SyncConnection = TGApp.App.RecordSync.SyncConnection;

/** 同步命令参数，其他字段由原调用方保持各命令的类型。 @since Beta v0.14.2 */
export type SyncConnectionArgs = TGApp.App.RecordSync.SyncConnectionArgs;

/**
 * 后端仅在历史对象读回验证后返回 ID；确认最新快照是独立结果。
 * @since Beta v0.14.2
 */
export type PublishOutcome = TGApp.App.RecordSync.PublishOutcome;

/** 只包含系统凭据状态和凭据绑定信息，不包含密码。 @since Beta v0.14.2 */
export type SyncCredentialStatus = TGApp.App.RecordSync.SyncCredentialStatus;

/** 同步步骤的可视化标题。 @since Beta v0.14.2 */
export const syncStepItems: Array<{ id: SyncStep; title: string }> = [
  { id: 1, title: "连接" },
  { id: 2, title: "目录" },
  { id: 3, title: "同步" },
];

/** 历史快照页每页显示的数量。 @since Beta v0.14.2 */
export const syncHistoryPageSize = 10;

const AddressKey = "teyvatGuideSyncAddress";
const DirectoryKey = "teyvatGuideSyncDirectory";
const DirectoryPathKey = "teyvatGuideSyncDirectoryPath";
const UsernameKey = "teyvatGuideSyncUsername";

/**
 * 创建 WebDAV 同步向导的响应式状态。
 * @since Beta v0.14.2
 * @param visible - 浮层可见状态
 * @returns 同步向导状态与派生条件
 */
export function createWebdavSyncState(visible: Ref<boolean>) {
  const appStore = useAppStore();
  const titleId = useId();
  const serverAddressInputId = useId();
  const directoryInputId = useId();
  const usernameInputId = useId();
  const passwordInputId = useId();
  const serverAddress = ref<string>(localStorage.getItem(AddressKey) ?? "");
  const directory = ref<string>(localStorage.getItem(DirectoryKey) ?? "");
  const directoryPath = ref<string>(localStorage.getItem(DirectoryPathKey) ?? "");
  const username = ref<string>(localStorage.getItem(UsernameKey) ?? "");
  const password = ref<string>("");
  const pendingCredentialSave = ref<boolean>(false);
  const directoryListing = shallowRef<SyncDirectoryListing | null>(null);
  const directoryScan = shallowRef<SyncDirectoryScan | null>(null);
  const browseError = ref<string>("");
  const confirmedAddress = ref<string>("");
  const historyId = ref<string>("");
  const viewState = ref<SyncView>("connection");
  const historyView = computed<boolean>(() => viewState.value === "history");
  const resultView = computed<boolean>(
    () => viewState.value === "result" || viewState.value === "conflicts",
  );
  const historyPage = ref<number>(1);
  const loadingSummaryId = ref<string | null>(null);
  const historySummaryCache = shallowRef<TGApp.App.RecordSync.SnapshotSummaryCache>({});
  const pullSource = ref<"latest" | "history">("latest");
  const connectionTestState = ref<"idle" | "success" | "error">("idle");
  const unsafeHttp = ref<boolean>(false);
  const compatibilityMode = ref<boolean>(false);
  const step = computed<SyncStep>(() => {
    if (viewState.value === "connection") return 1;
    if (viewState.value === "directory") return 2;
    return 3;
  });
  const busyOperation = ref<SyncBusyOperation | null>(null);
  const credentialStatus = shallowRef<SyncCredentialStatus | null | undefined>(undefined);
  const credentialSession = ref<string | null>(null);
  const publishText = ref<string>("");
  const publication = shallowRef<TGApp.App.RecordSync.PublishOutcome | null>(null);
  const publishedId = computed<string>(() => publication.value?.snapshotId ?? "");
  const confirmationPending = computed<boolean>(
    () => publication.value?.currentConfirmed === false && publication.value?.historyOnly !== true,
  );
  const pullError = ref<string>("");
  const pullStats = shallowRef<TGApp.App.RecordSync.ImportStats | null>(null);
  const selectedAdoptionTypes = ref<Array<TGApp.App.RecordSync.ConflictChallengeTable>>([]);
  const conflictView = computed<boolean>(() => viewState.value === "conflicts");
  const conflictDecisions = ref<Record<string, TGApp.App.RecordSync.ConflictDecision>>({});
  const panelVersion = ref<number>(0);
  const endpointVersion = ref<number>(0);
  const credentialSessionVersion = ref<number>(0);
  const historyVersion = ref<number>(0);
  const latestStatusRequest = ref<number>(0);

  /** 切换向导视图，所有步骤和结果视图均由此状态派生。 @since Beta v0.14.2 */
  function setView(next: SyncView): void {
    viewState.value = next;
  }

  const scanTitle = computed<string>(() => {
    if (compatibilityMode.value && directoryScan.value?.publishExpectation?.kind === "append") {
      return "兼容模式";
    }
    switch (directoryScan.value?.kind) {
      case "empty":
        return "开始首次同步";
      case "retry":
        return "可重试首次同步";
      case "ready":
        return directoryScan.value.publishExpectation
          ? "远程记录已就绪"
          : "远程记录可拉取，上传受限";
      case "history":
        return "可从历史快照恢复";
      case "foreign":
        return "此目录包含其他文件";
      case "invalid":
        return "当前快照不可用";
      default:
        return "未能完整检查目录";
    }
  });
  const scanTone = computed<string>(() => {
    if (directoryScan.value?.kind === "invalid") return "error";
    if (directoryScan.value?.publishExpectation) return "success";
    return "warning";
  });
  const scanIcon = computed<string>(() => {
    if (scanTone.value === "error") return "mdi-alert-circle-outline";
    if (scanTone.value === "warning") return "mdi-cloud-alert-outline";
    return directoryScan.value?.kind === "empty"
      ? "mdi-cloud-upload-outline"
      : "mdi-check-circle-outline";
  });
  const historyPageIds = computed<Array<string>>(() => {
    const start = (historyPage.value - 1) * syncHistoryPageSize;
    return directoryScan.value?.historyIds.slice(start, start + syncHistoryPageSize) ?? [];
  });
  const connectionTestIcon = computed<string>(() => {
    if (connectionTestState.value === "success") return "mdi-check-circle-outline";
    if (connectionTestState.value === "error") return "mdi-close-circle-outline";
    return "mdi-connection";
  });
  const busy = computed<boolean>(() => busyOperation.value !== null);
  // 按需查询不阻止返回或关闭。请求完成前，其他同步操作仍沿用互斥检查。
  const navigationLocked = computed<boolean>(
    () => busy.value && busyOperation.value !== "summaries",
  );
  const connectionTestLabel = computed<string>(() => {
    if (busyOperation.value === "test") return "测试中…";
    if (connectionTestState.value === "success") return "连接成功";
    if (connectionTestState.value === "error") return "重试连接";
    return "测试连接";
  });

  /**
   * 将当前 WebDAV 地址与目录合成为同步端点。
   * @since Beta v0.14.2
   * @param path - 相对目录
   * @param selectedPath - 已选目录的原始相对路径
   * @returns 合法同步端点；输入无效时返回 null
   */
  function composeEndpoint(
    path = directory.value,
    selectedPath = directoryPath.value,
  ): ComposedEndpoint | null {
    return composeWebdavEndpoint(serverAddress.value, path, selectedPath);
  }

  /**
   * 读取当前表单中的 WebDAV 连接设置。
   * @since Beta v0.14.2
   * @returns 当前设置；地址或账号无效时返回 null
   */
  function getSettings(): SyncSettings | null {
    const endpoint = composeEndpoint();
    const account = username.value.trim();
    if (endpoint === null || !isValidUsername(account)) return null;
    return { address: endpoint.address, username: account, protocol: endpoint.protocol };
  }

  /**
   * 创建当前表单使用的同步连接参数。
   * @since Beta v0.14.2
   * @param address - 已验证的 WebDAV 目录地址
   * @param connectionPassword - 手动密码或 null
   * @returns 当前账号与传输选项组成的连接
   */
  function createConnection(address: string, connectionPassword: string | null): SyncConnection {
    return {
      address,
      username: username.value.trim(),
      password: connectionPassword,
      useProxy: appStore.useProxy,
      unsafeHttp: unsafeHttp.value,
      compatibilityMode: compatibilityMode.value,
    };
  }

  const syncSettings = computed<SyncSettings | null>(getSettings);
  const isHttp = computed<boolean>(() =>
    serverAddress.value.trim().toLowerCase().startsWith("http://"),
  );
  const serverAddressError = computed<string>(() => {
    const value = serverAddress.value.trim();
    if (value === "") return "";
    return parseBaseAddress(serverAddress.value) === null
      ? "请输入不含账号、查询或片段的 HTTP(S) 地址。"
      : "";
  });
  const usernameError = computed<string>(() => {
    const value = username.value.trim();
    if (value === "") return "";
    return isValidUsername(value)
      ? ""
      : "用户名不能包含冒号或控制字符，且不超过 1024 个 UTF-8 字节。";
  });
  const directoryError = computed<string>(() => {
    const value = directory.value.trim();
    if (value === "") return "";
    return parseDirectory(directory.value) === null ? "请检查目录中的空段、特殊字符或编码。" : "";
  });
  const canUseEndpoint = computed<boolean>(
    () =>
      syncSettings.value !== null && (syncSettings.value.protocol === "https:" || unsafeHttp.value),
  );
  const canUseCredentialEndpoint = computed<boolean>(() => {
    const base = parseBaseAddress(serverAddress.value);
    return base !== null && (base.protocol === "https:" || unsafeHttp.value);
  });
  const canOfferCredentialSave = computed<boolean>(
    () => credentialStatus.value?.available === true,
  );
  const passwordBytes = computed<number>(() => new TextEncoder().encode(password.value).length);
  const passwordError = computed<string>(() => {
    if (password.value === "") return "";
    return passwordBytes.value <= 4096 && !hasControlChars(password.value)
      ? ""
      : "密码不能包含控制字符，且不超过 4096 个 UTF-8 字节。";
  });
  const canSaveCredential = computed<boolean>(() => {
    const status = credentialStatus.value;
    return (
      status?.available === true &&
      canUseCredentialEndpoint.value &&
      isValidUsername(username.value.trim()) &&
      passwordError.value === "" &&
      passwordBytes.value > 0 &&
      passwordBytes.value <= status.maxPasswordBytes
    );
  });
  const hasSavedCredential = computed<boolean>(() => credentialStatus.value?.hasSaved === true);
  const waitingForSavedPassword = computed<boolean>(
    () => !password.value && credentialStatus.value === undefined,
  );
  const isSavedCredentialMatch = computed<boolean>(() => {
    const status = credentialStatus.value;
    return (
      status?.hasSaved === true &&
      status.saved !== null &&
      isAddressInScope(status.saved.address, serverAddress.value.trim()) &&
      status.saved.username === username.value.trim()
    );
  });
  const canUseSavedBase = computed<boolean>(
    () =>
      credentialStatus.value?.available === true &&
      canUseCredentialEndpoint.value &&
      isSavedCredentialMatch.value,
  );
  const canUseSavedPassword = computed<boolean>(() => {
    const status = credentialStatus.value;
    const settings = syncSettings.value;
    return (
      status?.available === true &&
      status.hasSaved &&
      status.saved !== null &&
      settings !== null &&
      canUseEndpoint.value &&
      status.saved.username === settings.username &&
      isAddressInScope(status.saved.address, settings.address)
    );
  });
  const credentialRemembered = computed<boolean>(
    () => pendingCredentialSave.value || isSavedCredentialMatch.value,
  );
  const canForgetCredential = computed<boolean>(
    () => hasSavedCredential.value && !isSavedCredentialMatch.value,
  );
  const credentialToggleDisabled = computed<boolean>(() => {
    if (busy.value || credentialStatus.value === undefined) return true;
    return !credentialRemembered.value && !canSaveCredential.value;
  });
  const canRecoverSavedPassword = computed<boolean>(() => {
    const status = credentialStatus.value;
    return (
      status?.available === true &&
      status.hasSaved &&
      status.saved !== null &&
      status.saved.username === username.value.trim() &&
      isAddressInScope(serverAddress.value.trim(), status.saved.address)
    );
  });
  const credentialHint = computed<string>(() => {
    const status = credentialStatus.value;
    if (passwordError.value !== "") return "";
    if (status === undefined) return "正在查询本机密码状态…";
    if (status === null) return "系统凭据库不可用，可手动输入密码。";
    if (
      status.available &&
      status.maxPasswordBytes > 0 &&
      passwordBytes.value > status.maxPasswordBytes
    ) {
      return `当前系统凭据库最多支持 ${status.maxPasswordBytes} 个 UTF-8 字节，可继续手动同步。`;
    }
    if (!status.available) return "系统凭据库不可用，可手动输入密码。";

    if (pendingCredentialSave.value && hasSavedCredential.value && !isSavedCredentialMatch.value) {
      return "点击下一步时替换本机已存密码。";
    }
    if (pendingCredentialSave.value) return "点击下一步时记住密码。";
    if (
      password.value === "" &&
      (isSavedCredentialMatch.value || canRecoverSavedPassword.value) &&
      isHttp.value &&
      !unsafeHttp.value
    ) {
      return "密码已记住，确认下方 HTTP 选项后即可使用。";
    }
    if (canUseSavedPassword.value || canUseSavedBase.value) {
      return password.value === "" ? "将使用本机已保存的密码。" : "留空可使用本机已保存的密码。";
    }
    if (canRecoverSavedPassword.value) return "将使用本机密码测试已保存的目录。";
    if (status.hasSaved) {
      return status.saved === null
        ? "没有可用的本机密码，请手动输入或重新保存。"
        : "本机密码不适用于此地址范围或账号，请手动输入。";
    }
    return "";
  });
  const canContinue = computed<boolean>(() => {
    if (busy.value || waitingForSavedPassword.value) return false;
    if (parseBaseAddress(serverAddress.value) === null) return false;
    if (isHttp.value && !unsafeHttp.value) return false;
    if (!isValidUsername(username.value.trim())) return false;
    if (passwordError.value !== "") return false;
    return (
      passwordBytes.value > 0 ||
      canUseSavedPassword.value ||
      canUseSavedBase.value ||
      canRecoverSavedPassword.value
    );
  });
  const canTestConnection = computed<boolean>(() => {
    if (
      busy.value ||
      parseBaseAddress(serverAddress.value) === null ||
      !isValidUsername(username.value.trim()) ||
      passwordError.value !== ""
    )
      return false;
    if (passwordBytes.value > 0) return true;
    const status = credentialStatus.value;
    return (
      status?.hasSaved === true &&
      status.saved !== null &&
      status.saved.username === username.value.trim() &&
      (isAddressInScope(status.saved.address, serverAddress.value.trim()) ||
        isAddressInScope(serverAddress.value.trim(), status.saved.address))
    );
  });
  const canUseConnection = computed<boolean>(() => {
    if (busy.value || waitingForSavedPassword.value) return false;
    if (!canUseEndpoint.value || directoryError.value !== "" || passwordError.value !== "") {
      return false;
    }
    return passwordBytes.value > 0 || canUseSavedPassword.value;
  });
  const scanMatches = computed<boolean>(
    () => directoryScan.value !== null && confirmedAddress.value === syncSettings.value?.address,
  );
  const canPublishRecords = computed<boolean>(
    () =>
      step.value === 3 &&
      canUseConnection.value &&
      scanMatches.value &&
      !!directoryScan.value?.publishExpectation &&
      (directoryScan.value.publishExpectation.kind === "append") === compatibilityMode.value,
  );
  const canPullLatestRecords = computed<boolean>(
    () =>
      step.value === 3 &&
      canUseConnection.value &&
      scanMatches.value &&
      !compatibilityMode.value &&
      directoryScan.value?.canPull === true,
  );
  const canPullHistoryRecords = computed<boolean>(
    () =>
      step.value === 3 &&
      canUseConnection.value &&
      scanMatches.value &&
      historyId.value.trim() !== "",
  );
  const footerHint = computed<string>(() => {
    if (waitingForSavedPassword.value) return "正在查询本机密码状态…";
    if (step.value === 1) {
      if (parseBaseAddress(serverAddress.value) === null) {
        return "请填写有效的 WebDAV 地址和用户名。";
      }
      if (!isValidUsername(username.value.trim())) {
        return "请填写有效的 WebDAV 用户名。";
      }
      if (isHttp.value && !unsafeHttp.value) {
        return "使用 HTTP 前请勾选「允许使用未加密的 HTTP」。";
      }
      if (passwordError.value !== "") return "请检查密码格式。";
      if (passwordBytes.value === 0 && !canUseSavedPassword.value) {
        if (canRecoverSavedPassword.value) {
          return "本机已保存此 WebDAV 服务器的密码，请在下一步修正目录后继续。";
        }
        return "请输入密码，或使用本机已保存的密码。";
      }
      return "测试连接只读验证，不会上传记录。";
    }
    if (!canUseEndpoint.value) return "请检查 WebDAV 地址、目录和 HTTP 安全选项。";
    if (passwordError.value !== "") return "请返回上一步检查密码格式。";
    if (passwordBytes.value === 0 && !canUseSavedPassword.value) {
      return "目录与本机密码不匹配，请调整目录或返回上一步输入密码。";
    }
    if (step.value === 2 && compatibilityMode.value)
      return "请选择独立空目录，或之前用于兼容模式的目录。";
    if (step.value === 2)
      return busyOperation.value === "scan"
        ? "正在只读检查目录与快照…"
        : "确认后检查目录，不会写入远程内容。";
    return directoryScan.value?.publishExpectation
      ? "上传前仍会重新检查远程快照。"
      : "可选择其他目录，或按已知历史 ID 恢复。";
  });
  const conflictSelection = computed<TGApp.App.RecordSync.ConflictSelection>(() =>
    createConflictSelection(
      pullStats.value,
      { adoptedTypes: selectedAdoptionTypes.value, decisions: conflictDecisions.value },
      maskUidTail,
    ),
  );
  const omittedConflicts = computed<number>(() => pullStats.value?.omittedConflicts ?? 0);
  const hasAdoptedRecords = computed<boolean>(() =>
    conflictSelection.value.rows.some((row) => row.adopted > 0),
  );
  const selectedConflictCount = computed<number>(() => conflictSelection.value.selectedCount);
  const retainedConflictCount = computed<number>(() => conflictSelection.value.retainedCount);

  /**
   * 获取可用于只读目录浏览的连接参数。
   * @since Beta v0.14.2
   * @param endpoint - 待浏览的完整目录地址
   * @returns 连接参数；超出凭据范围或输入无效时返回 null
   */
  function getDirectoryConnection(endpoint: ComposedEndpoint | null): SyncConnection | null {
    if (
      endpoint === null ||
      !canUseCredentialEndpoint.value ||
      !isValidUsername(username.value.trim()) ||
      passwordError.value !== ""
    )
      return null;
    const saved = credentialStatus.value?.saved;
    if (
      password.value === "" &&
      (credentialStatus.value?.available !== true ||
        saved === null ||
        saved === undefined ||
        !isAddressInScope(saved.address, endpoint.address) ||
        saved.username !== username.value.trim())
    )
      return null;
    return createConnection(endpoint.address, password.value || null);
  }

  return {
    appStore,
    visible,
    titleId,
    stepItems: syncStepItems,
    serverAddressInputId,
    directoryInputId,
    usernameInputId,
    passwordInputId,
    serverAddress,
    directory,
    directoryPath,
    username,
    password,
    pendingCredentialSave,
    directoryListing,
    directoryScan,
    browseError,
    confirmedAddress,
    scanTitle,
    scanTone,
    scanIcon,
    historyId,
    setView,
    historyView,
    resultView,
    historyPage,
    loadingSummaryId,
    historySummaryCache,
    historyPageIds,
    pullSource,
    connectionTestState,
    connectionTestIcon,
    unsafeHttp,
    compatibilityMode,
    step,
    busyOperation,
    busy,
    navigationLocked,
    connectionTestLabel,
    credentialStatus,
    credentialSession,
    publishText,
    publication,
    publishedId,
    confirmationPending,
    pullError,
    pullStats,
    selectedAdoptionTypes,
    conflictView,
    conflictDecisions,
    panelVersion,
    endpointVersion,
    credentialSessionVersion,
    historyVersion,
    latestStatusRequest,
    syncSettings,
    isHttp,
    serverAddressError,
    usernameError,
    directoryError,
    canUseEndpoint,
    canUseCredentialEndpoint,
    canOfferCredentialSave,
    passwordBytes,
    passwordError,
    canSaveCredential,
    hasSavedCredential,
    waitingForSavedPassword,
    isSavedCredentialMatch,
    canUseSavedBase,
    canUseSavedPassword,
    credentialRemembered,
    canForgetCredential,
    credentialToggleDisabled,
    canRecoverSavedPassword,
    credentialHint,
    canContinue,
    canTestConnection,
    canUseConnection,
    scanMatches,
    canPublishRecords,
    canPullLatestRecords,
    canPullHistoryRecords,
    footerHint,
    composeEndpoint,
    getSettings,
    createConnection,
    getDirectoryConnection,
    conflictSelection,
    omittedConflicts,
    hasAdoptedRecords,
    selectedConflictCount,
    retainedConflictCount,
    historyPageSize: syncHistoryPageSize,
  };
}

/** WebDAV 同步向导响应式状态协议。 @since Beta v0.14.2 */
export type WebdavSyncState = ReturnType<typeof createWebdavSyncState>;
