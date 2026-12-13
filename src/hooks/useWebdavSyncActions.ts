/**
 * WebDAV 同步向导的目录、历史与记录操作。
 * @since Beta v0.14.2
 */

import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import TGSqlite from "@Sql/index.js";
import {
  describeWebdavFailure,
  isAddressInScope,
  parseBaseAddress,
  webdavErrorCode,
} from "@utils/sync/webdav.js";

import { createWebdavSyncCredentials } from "./useWebdavSyncCredentials.js";
import type {
  PublishOutcome,
  SyncConnection,
  SyncDirectoryListing,
  SyncDirectoryScan,
  SyncOperation,
  WebdavSyncState,
} from "./useWebdavSyncState.js";

const connectionTestLifetimeMs = 30_000;

/**
 * 创建 WebDAV 同步向导的异步操作。
 * @since Beta v0.14.2
 * @param state - 同步向导响应式状态
 * @returns 目录、历史和记录操作入口
 */
export function createWebdavSyncActions(state: WebdavSyncState) {
  const {
    visible,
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
    unsafeHttp,
    compatibilityMode,
    step,
    busyOperation,
    credentialStatus,
    publishText,
    publication,
    confirmationPending,
    pullError,
    pullStats,
    selectedAdoptionTypes,
    conflictView,
    conflictDecisions,
    panelVersion,
    endpointVersion,
    historyVersion,
    syncSettings,
    canUseEndpoint,
    waitingForSavedPassword,
    canUseSavedPassword,
    canRecoverSavedPassword,
    canTestConnection,
    canUseConnection,
    canPublishRecords,
    canPullLatestRecords,
    canPullHistoryRecords,
    conflictSelection,
    selectedConflictCount,
    composeEndpoint,
    createConnection,
    getDirectoryConnection,
  } = state;
  const credentials = createWebdavSyncCredentials(state);
  const { isCurrentEndpoint, invokeWithCredentialSession, saveCredential } = credentials;
  let connectionTestSucceededAt = 0;

  /**
   * 只清理拉取结果和冲突草稿，保留上传 ID 与核对入口。
   * @since Beta v0.14.2
   */
  function resetPullResult(): void {
    pullStats.value = null;
    pullError.value = "";
    if (resultView.value) setView("operations");
  }

  /** 切换端点、关闭向导或确认新发布时清空所有结果。 @since Beta v0.14.2 */
  function resetResult(): void {
    publishText.value = "";
    publication.value = null;
    resetPullResult();
  }

  /**
   * 复制快照 ID 并报告结果。
   * @since Beta v0.14.2
   * @param snapshotId - 快照 ID
   */
  async function copySnapshotId(snapshotId: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(snapshotId);
      showSnackbar.success("已复制快照 ID");
    } catch {
      showSnackbar.error("复制失败，可选中快照 ID 手动复制。");
    }
  }

  /**
   * 手动输入优先；仅完整目录地址和用户名匹配时使用已保存的密码。
   * @since Beta v0.14.2
   * @returns 本次操作的连接参数，未满足条件时提示并返回空值
   */
  function getSyncConnection(): SyncConnection | null {
    const settings = syncSettings.value;
    if (!settings || !canUseEndpoint.value) {
      showSnackbar.error("请检查 WebDAV 地址、目录、用户名和 HTTP 安全选项。");
      return null;
    }
    const manualPassword = password.value;
    if (!manualPassword && !canUseSavedPassword.value) {
      showSnackbar.error("请输入 WebDAV 密码。");
      return null;
    }
    return createConnection(settings.address, manualPassword || null);
  }

  /**
   * 第一步只读验证填写的地址与账号；已存密码仍只用于其绑定的完整目录。
   * @since Beta v0.14.2
   */
  async function verifyConnection(operation: "test" | "continue"): Promise<boolean> {
    if (!visible.value || step.value !== 1 || !canTestConnection.value) return false;
    if (state.isHttp.value && !unsafeHttp.value) {
      showSnackbar.warn("请先勾选「允许使用未加密的 HTTP」，再测试连接。");
      return false;
    }
    if (password.value === "" && credentialStatus.value?.available !== true) {
      showSnackbar.error("系统密码暂不可用，请授权访问系统凭据库或手动输入密码。");
      return false;
    }
    // 表单、凭据会话或面板变化时，监听器会同步重置测试状态。手动测试始终发起请求。
    const elapsed = Date.now() - connectionTestSucceededAt;
    if (
      operation === "continue" &&
      connectionTestState.value === "success" &&
      elapsed >= 0 &&
      elapsed < connectionTestLifetimeMs
    )
      return true;
    const saved = credentialStatus.value?.saved;
    const baseAddress = serverAddress.value.trim();
    const address =
      password.value !== "" || (saved && isAddressInScope(saved.address, baseAddress))
        ? baseAddress
        : saved?.address;
    if (address === undefined) return false;
    const connection = createConnection(address, password.value || null);
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    connectionTestState.value = "idle";
    busyOperation.value = operation;
    try {
      await invokeWithCredentialSession<void>("plugin:record-sync|test_connection", { connection });
      if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
        connectionTestSucceededAt = Date.now();
        connectionTestState.value = "success";
        return true;
      }
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
        connectionTestState.value = "error";
        showSnackbar.error(
          describeWebdavFailure(error, "连接失败，请检查地址、账号密码和网络后重试。"),
        );
      }
    } finally {
      busyOperation.value = null;
    }
    return false;
  }

  /**
   * 测试当前第一步连接设置。
   * @since Beta v0.14.2
   */
  async function testConnection(): Promise<void> {
    if (await verifyConnection("test")) {
      showSnackbar.success("连接成功，可以继续设置同步目录。");
    }
  }

  /**
   * 验证连接并进入目录步骤。
   * @since Beta v0.14.2
   */
  async function goToDirectoryStep(): Promise<void> {
    if (!state.canContinue.value) return;
    if (
      !(await verifyConnection("continue")) ||
      connectionTestState.value !== "success" ||
      !state.canContinue.value
    )
      return;
    if (!pendingCredentialSave.value) {
      setView("directory");
      const saved = credentialStatus.value?.saved;
      // 只为未填写目录的旧配置恢复路径，不替换用户指定的同步目标。
      if (
        directory.value.trim() === "" &&
        getDirectoryConnection(composeEndpoint()) === null &&
        saved &&
        canRecoverSavedPassword.value
      ) {
        const base = parseBaseAddress(serverAddress.value);
        const savedUrl = parseBaseAddress(saved.address);
        if (base && savedUrl) {
          try {
            const baseSegments = base.pathname
              .replace(/^\/+|\/+$/g, "")
              .split("/")
              .filter(Boolean);
            const segments = savedUrl.pathname
              .replace(/^\/+|\/+$/g, "")
              .split("/")
              .slice(baseSegments.length);
            const candidate = segments.map(decodeURIComponent).join("/");
            const encoded = segments.join("/");
            if (!getDirectoryConnection(composeEndpoint(candidate, encoded)))
              throw new Error("legacy-path");
            directoryPath.value = encoded;
            directory.value = candidate;
          } catch {
            setView("connection");
            showSnackbar.warn("旧版保存的地址无法安全转换，请重新输入密码后继续。");
            return;
          }
        }
      }
      await browseDirectory(directory.value);
      return;
    }
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const connection = createConnection(serverAddress.value.trim(), password.value || null);
    busyOperation.value = "save";
    try {
      const saved = await saveCredential(connection, panelAtStart, endpointAtStart);
      if (saved && isCurrentEndpoint(panelAtStart, endpointAtStart)) {
        tryPersistEndpoint();
        setView("directory");
      }
    } finally {
      busyOperation.value = null;
    }
    if (step.value === 2) await browseDirectory(directory.value);
  }

  /**
   * 返回上一个同步向导步骤。
   * @since Beta v0.14.2
   */
  function goBackStep(): void {
    if (state.busy.value) return;
    setView(step.value === 3 ? "directory" : "connection");
  }

  /**
   * 使当前目录扫描与历史结果失效。
   * @since Beta v0.14.2
   */
  function invalidateDirectoryScan(): void {
    historyPage.value = 1;
    historySummaryCache.value = {};
    directoryScan.value = null;
    confirmedAddress.value = "";
    if (step.value === 3) setView("directory");
  }

  /**
   * 浏览远程 WebDAV 子目录。
   * @since Beta v0.14.2
   * @param path - 待浏览的目录路径
   * @param child - 点击子目录时服务器返回的原始路径段
   */
  async function browseDirectory(path: string, child?: string): Promise<void> {
    if (!visible.value || state.busy.value || step.value !== 2) return;
    const selected =
      child === undefined
        ? directoryPath.value
        : [composeEndpoint()?.encodedDirectory, child].filter(Boolean).join("/");
    const endpoint = composeEndpoint(path, selected);
    const connection = getDirectoryConnection(endpoint);
    if (!endpoint || !connection) {
      browseError.value = "无法访问此目录；请检查路径，超出已保存地址范围时需返回连接设置。";
      return;
    }
    // 列目录失败时仍允许手动检查，但不能把上一个目录当作本次选择。
    directoryPath.value = endpoint.encodedDirectory;
    directory.value = path;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    busyOperation.value = "browse";
    browseError.value = "";
    directoryListing.value = null;
    try {
      const listing = await invokeWithCredentialSession<SyncDirectoryListing>(
        "plugin:record-sync|list_directories",
        { connection },
      );
      if (isCurrentEndpoint(panelAtStart, endpointAtStart)) directoryListing.value = listing;
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart))
        browseError.value = describeWebdavFailure(
          error,
          "无法列出远程目录，可手动填写路径后检查。",
        );
    } finally {
      busyOperation.value = null;
    }
  }

  /**
   * 打开冲突处理视图。
   * @since Beta v0.14.2
   */
  function openConflictView(): void {
    if (state.busy.value || !resultView.value) return;
    setView("conflicts");
  }

  /** 从历史快照页返回同步操作页。 @since Beta v0.14.2 */
  function closeHistoryView(): void {
    if (state.navigationLocked.value || !historyView.value) return;
    setView("operations");
  }

  /** 从操作页打开最近一次拉取结果。 @since Beta v0.14.2 */
  function showResultView(): void {
    if (state.busy.value || step.value !== 3 || pullStats.value === null) return;
    setView("result");
  }

  /**
   * 从结果视图返回同步结果或操作页。
   * @since Beta v0.14.2
   */
  function returnFromResult(): void {
    if (state.busy.value || !resultView.value) return;
    setView(conflictView.value ? "result" : "operations");
  }

  /**
   * 对照当前快照分别更新最新拉取和发布状态，按 ID 拉取的历史不随当前快照变化。
   * @since Beta v0.14.2
   * @param current - 目录扫描结果，或拉取、核对得到的当前快照来源
   */
  function reconcileSnapshotResult(
    current: SyncDirectoryScan | TGApp.App.RecordSync.ImportStats["source"],
  ): void {
    const isScan = "canPull" in current;
    const sha256 = isScan ? current.snapshotSha256 : current.sha256;
    const latestPull = pullSource.value === "latest" ? pullStats.value?.source : undefined;
    const matches = (source: TGApp.App.RecordSync.ImportStats["source"]): boolean =>
      (!isScan || current.canPull) &&
      current.snapshotId === source.snapshotId &&
      sha256 === source.sha256;
    if (latestPull && !matches(latestPull)) {
      resetPullResult();
      showSnackbar.warn("远程快照已变化或不可用，请重新拉取后再处理冲突。");
    }
    const published = publication.value;
    if (!published || published.historyOnly) return;
    const sameSnapshot = matches(published);
    // 拉取最新记录不会核对独立清单，单凭来源相同不能确认发布。
    if (sameSnapshot && !isScan) return;
    if (sameSnapshot && isScan && current.historyVerified) {
      if (confirmationPending.value) confirmPublication(published);
      return;
    }
    // 当前快照或独立清单已变化时，保留原上传 ID 供手动核对。
    if (published.currentConfirmed)
      publication.value = { ...published, currentConfirmed: false, currentIssue: "unknown" };
    publishText.value = sameSnapshot
      ? "当前快照内容一致，未能验证历史清单，请稍后重新核对。"
      : "未能确认上传结果为最新快照，请保留快照 ID 并稍后重新核对。";
  }

  /**
   * 最新快照变化后清除旧上传条件，仍允许重新拉取，刷新目录后再允许上传。
   * @since Beta v0.14.2
   * @param source - 本次拉取的来源；采用时发现最新快照已变更但未知新来源时为 null
   */
  function updateLatestSnapshot(source: TGApp.App.RecordSync.ImportStats["source"] | null): void {
    const scan = directoryScan.value;
    if (source) reconcileSnapshotResult(source);
    if (
      !scan ||
      (source && scan.snapshotId === source.snapshotId && scan.snapshotSha256 === source.sha256)
    )
      return;
    historySummaryCache.value = {};
    historyPage.value = 1;
    directoryScan.value = {
      kind: source ? "ready" : "unverified",
      snapshotId: source?.snapshotId ?? null,
      snapshotSha256: source?.sha256 ?? null,
      historyVerified: false,
      historyListed: false,
      historyIds: source
        ? [source.snapshotId, ...scan.historyIds.filter((id) => id !== source.snapshotId)]
        : [],
      publishExpectation: null,
      canPull: true,
      message: source ? "已拉取新的当前快照，请刷新目录后再上传。" : "请刷新目录后再上传。",
    };
    if (!source) reconcileSnapshotResult(directoryScan.value);
  }

  /**
   * 只读刷新目录和当前快照，清空历史概要缓存，保留手动输入的快照 ID。
   * @since Beta v0.14.2
   */
  async function refreshRemoteDirectory(): Promise<void> {
    if (!visible.value || state.busy.value || step.value !== 3 || !canUseConnection.value) return;
    const connection = getSyncConnection();
    if (connection === null) return;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    busyOperation.value = "scan";
    try {
      const result = await invokeWithCredentialSession<SyncDirectoryScan>(
        "plugin:record-sync|scan_directory",
        { connection },
      );
      if (!isCurrentEndpoint(panelAtStart, endpointAtStart)) return;
      reconcileSnapshotResult(result);
      directoryScan.value = result;
      confirmedAddress.value = connection.address;
      historySummaryCache.value = {};
      const pages = Math.max(1, Math.ceil(result.historyIds.length / state.historyPageSize));
      historyPage.value = Math.min(historyPage.value, pages);
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart))
        showSnackbar.error(describeWebdavFailure(error, "刷新失败，请检查连接后重试。"));
    } finally {
      busyOperation.value = null;
    }
  }

  /**
   * 打开历史快照视图，直接显示目录扫描得到的 ID。
   * @since Beta v0.14.2
   */
  function openHistoryView(): void {
    if (state.busy.value || !canUseConnection.value) return;
    setView("history");
    historyPage.value = 1;
  }

  /**
   * 切换历史快照分页。
   * @since Beta v0.14.2
   * @param page - 目标页码
   */
  function changeHistoryPage(page: number): void {
    if (state.busy.value) return;
    const pages = Math.max(
      1,
      Math.ceil((directoryScan.value?.historyIds.length ?? 0) / state.historyPageSize),
    );
    if (page < 1 || page > pages) return;
    historyPage.value = page;
  }

  /**
   * 按需读取一份历史快照的摘要，查看统计时才下载完整记录。
   * @since Beta v0.14.2
   * @param snapshotId - 当前页的快照 ID
   * @param includeCounts - 是否读取记录数量
   */
  async function loadHistorySummary(snapshotId: string, includeCounts = false): Promise<void> {
    if (!visible.value || state.busy.value || !historyView.value) return;
    if (!historyPageIds.value.includes(snapshotId)) return;
    const connection = getSyncConnection();
    if (connection === null) return;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const pageAtStart = historyPage.value;
    const isCurrent = (): boolean =>
      isCurrentEndpoint(panelAtStart, endpointAtStart) &&
      historyView.value &&
      historyPage.value === pageAtStart;
    const fallback = includeCounts ? "无法读取快照统计。" : "无法读取快照摘要。";
    busyOperation.value = "summaries";
    loadingSummaryId.value = snapshotId;
    try {
      const [summary] = await invokeWithCredentialSession<
        Array<TGApp.App.RecordSync.SnapshotSummary>
      >("plugin:record-sync|snapshot_summaries", {
        connection,
        includeCounts,
        snapshotIds: [snapshotId],
      });
      if (!isCurrent()) return;
      if (summary.error) {
        showSnackbar.error(describeWebdavFailure(summary.error, fallback));
        return;
      }
      historySummaryCache.value = { ...historySummaryCache.value, [snapshotId]: summary };
    } catch (error) {
      if (isCurrent()) showSnackbar.error(describeWebdavFailure(error, fallback));
    } finally {
      loadingSummaryId.value = null;
      busyOperation.value = null;
    }
  }

  /**
   * 拉取指定历史快照。
   * @since Beta v0.14.2
   * @param snapshotId - 快照 ID
   */
  async function pullHistorySnapshot(snapshotId: string): Promise<void> {
    if (state.busy.value || snapshotId.trim() === "") return;
    historyId.value = snapshotId.trim();
    await sync("pull", "history");
  }

  /**
   * 确认同步目录并扫描当前远程快照。
   * @since Beta v0.14.2
   */
  async function confirmDirectory(): Promise<void> {
    if (!visible.value || step.value !== 2 || !canUseConnection.value) return;
    const connection = getSyncConnection();
    if (connection === null) return;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    invalidateDirectoryScan();
    resetPullResult();
    historyId.value = "";
    busyOperation.value = "scan";
    try {
      const result = await invokeWithCredentialSession<SyncDirectoryScan>(
        "plugin:record-sync|scan_directory",
        { connection },
      );
      if (!isCurrentEndpoint(panelAtStart, endpointAtStart)) return;
      reconcileSnapshotResult(result);
      directoryScan.value = result;
      confirmedAddress.value = connection.address;
      tryPersistEndpoint();
      setView("operations");
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart))
        showSnackbar.error(
          describeWebdavFailure(error, "目录检查失败，请检查连接或选择其他目录。"),
        );
    } finally {
      busyOperation.value = null;
    }
  }

  /**
   * 将发布结果转换为界面状态。
   * @since Beta v0.14.2
   * @param outcome - 后端发布结果
   */
  function showPublishOutcome(outcome: PublishOutcome): void {
    publication.value = outcome;
    if (outcome.historyOnly) {
      publishText.value = "历史快照已保存，可按快照 ID 拉取。";
      return;
    }
    if (outcome.unchanged) {
      publishText.value = "本机记录与最新快照一致，无需重复上传。";
      return;
    }
    if (outcome.currentConfirmed) {
      publishText.value = "上传完成。可以在其他设备上拉取记录。";
      return;
    }
    const issue = outcome.currentIssue;
    const reason =
      issue === "conflict"
        ? "服务器拒绝更新最新快照"
        : issue === "auth"
          ? "没有权限更新最新快照"
          : "未能确认是否为最新快照";
    publishText.value = `历史快照已保存，${reason}。请记下快照 ID，可按 ID 拉取。`;
  }

  /**
   * 统一目录刷新与手动核对成功后的发布状态。
   * @since Beta v0.14.2
   * @param published - 已与当前快照及独立清单核对的发布结果
   */
  function confirmPublication(published: PublishOutcome): void {
    publication.value = { ...published, currentConfirmed: true, currentIssue: null };
    publishText.value = "已确认是最新快照。可以在其他设备上拉取记录。";
  }

  /**
   * 核对刚发布的历史快照是否已经成为最新快照。
   * @since Beta v0.14.2
   */
  async function checkPublish(): Promise<void> {
    if (
      !visible.value ||
      state.busy.value ||
      waitingForSavedPassword.value ||
      compatibilityMode.value
    )
      return;
    const published = publication.value;
    if (!published || !confirmationPending.value) return;
    const { snapshotId, sha256 } = published;
    const connection = getSyncConnection();
    if (!connection) return;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const isCurrent = (): boolean =>
      isCurrentEndpoint(panelAtStart, endpointAtStart) && publication.value === published;
    busyOperation.value = "check";
    try {
      const { currentConfirmed } = await invokeWithCredentialSession<{ currentConfirmed: boolean }>(
        "plugin:record-sync|check_publish",
        { connection, snapshotId, sha256 },
      );
      if (!isCurrent()) return;
      if (!currentConfirmed) {
        publishText.value = "这份历史快照不是最新快照，仍可按 ID 拉取。";
        return;
      }
      confirmPublication(published);
      reconcileSnapshotResult(published);
      if (directoryScan.value !== null) {
        directoryScan.value = {
          ...directoryScan.value,
          kind: "ready",
          snapshotId,
          snapshotSha256: sha256,
          historyVerified: true,
          canPull: true,
          publishExpectation: null,
          message: "已确认是最新快照，可以拉取；再次上传前请重新检查目录。",
        };
      }
    } catch (error) {
      if (isCurrent()) {
        publishText.value = `核对失败，未重新上传。${describeWebdavFailure(error, "请检查网络后重试。")}`;
      }
    } finally {
      busyOperation.value = null;
    }
  }

  /**
   * 一次确认后原子应用类型批量和逐条例外，绑定快照来源与本机基线。
   * @since Beta v0.14.2
   */
  async function adoptConflicts(): Promise<void> {
    if (
      !visible.value ||
      state.busy.value ||
      waitingForSavedPassword.value ||
      selectedConflictCount.value === 0
    )
      return;
    const stats = pullStats.value;
    if (stats === null) return;
    const {
      selectedOptions: selected,
      selectedRecords: conflictRecords,
      selectedCount: count,
      baselines: conflictBaselines,
      scopeDescription: scope,
    } = conflictSelection.value;
    const connection = getSyncConnection();
    if (!connection) return;

    const { snapshotId, sha256 } = stats.source;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const historyAtStart = historyVersion.value;
    const selectionAtStart = selectedAdoptionTypes.value;
    const decisionsAtStart = conflictDecisions.value;
    const isCurrent = (): boolean =>
      isCurrentEndpoint(panelAtStart, endpointAtStart) &&
      historyVersion.value === historyAtStart &&
      pullStats.value === stats &&
      selectedAdoptionTypes.value === selectionAtStart &&
      conflictDecisions.value === decisionsAtStart;
    busyOperation.value = "adopt";
    try {
      const confirmed = await showDialog.checkF({
        title: `采用 ${count} 条快照记录？`,
        text: `来源快照 ID：${snapshotId}\n${scope}。${selected.length > 0 ? "整类选择包含未展示的冲突，逐条保留的记录不会替换。" : "只替换所选记录。"}可能换回较旧成绩。祈愿与其他未选择的记录保留本机版本。`,
        confirmLabel: "采用所选快照记录",
        cancelLabel: "取消",
      });
      if (!confirmed || !isCurrent()) return;
      tryPersistEndpoint();
      await TGSqlite.getDB();
      if (!isCurrent()) return;
      const result = await invokeWithCredentialSession<TGApp.App.RecordSync.ImportStats>(
        "plugin:record-sync|pull",
        {
          connection,
          snapshotId,
          adoption: { source: pullSource.value, sha256, conflictBaselines, conflictRecords },
        },
      );
      if (isCurrent()) {
        pullError.value = "";
        pullStats.value = result;
        setView("result");
      }
    } catch (error) {
      if (!isCurrent()) return;
      const failure = describeWebdavFailure(error, "采用失败，请检查 WebDAV 配置、网络和数据。");
      const code = webdavErrorCode(error);
      // 后端仅在进入本机写入阶段前返回这些错误。重试仍须再次确认并校验来源和基线。
      if (code === "WEBDAV_NETWORK" || code === "WEBDAV_TIMEOUT" || code === "SYNC_BUSY") {
        showSnackbar.error(`${failure}。已保留选择，请重新确认采用。`, 3000);
        return;
      }
      resetPullResult();
      if (code === "SYNC_SNAPSHOT_CHANGED" && pullSource.value === "latest") {
        updateLatestSnapshot(null);
      }
      pullError.value =
        code === "SYNC_CONFLICT_STALE" ||
        code === "SYNC_SNAPSHOT_CHANGED" ||
        code === "SYNC_INVALID"
          ? failure
          : `${failure} 请重新拉取后再选择并确认采用。`;
    } finally {
      busyOperation.value = null;
    }
  }

  /**
   * 通过已经确认的连接手动发布或拉取记录。
   * @since Beta v0.14.2
   * @param operation - 同步操作方向
   * @param source - 拉取当前快照或指定的历史快照
   */
  async function sync(
    operation: SyncOperation,
    source: "latest" | "history" = "latest",
  ): Promise<void> {
    const canPull = source === "history" ? canPullHistoryRecords.value : canPullLatestRecords.value;
    if (operation === "publish" ? !canPublishRecords.value : !canPull) return;
    if (!visible.value || state.busy.value || waitingForSavedPassword.value) {
      return;
    }
    const connection = getSyncConnection();
    if (!connection) return;

    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const historyAtStart = historyVersion.value;
    const isCurrent = (): boolean =>
      isCurrentEndpoint(panelAtStart, endpointAtStart) &&
      (operation !== "pull" || historyVersion.value === historyAtStart);
    const expectation = directoryScan.value?.publishExpectation;
    if (operation === "publish" && !expectation) return;
    const snapshotId = operation === "pull" && source === "history" ? historyId.value.trim() : null;
    if (operation === "pull") pullSource.value = source;
    busyOperation.value = operation;
    try {
      if (operation === "publish") {
        const confirmed = await showDialog.checkF({
          title: "上传本机记录？",
          text: compatibilityMode.value
            ? "游戏 UID 和记录会保存为新的历史快照，不会更新当前快照。"
            : "游戏 UID 和记录会保存到你指定的 WebDAV 目录。",
          confirmLabel: "确定",
        });
        if (!confirmed || !isCurrent()) return;
        resetResult();
      } else {
        resetPullResult();
      }

      tryPersistEndpoint();
      await TGSqlite.getDB();
      if (!isCurrent()) return;
      if (operation === "publish") {
        const outcome = await invokeWithCredentialSession<PublishOutcome>(
          "plugin:record-sync|publish",
          {
            connection,
            expectation,
          },
        );
        if (isCurrent()) {
          showPublishOutcome(outcome);
          const previousIds = directoryScan.value?.historyIds ?? [];
          const historyIds = outcome.unchanged
            ? previousIds
            : [outcome.snapshotId, ...previousIds.filter((id) => id !== outcome.snapshotId)];
          const historyListed = directoryScan.value?.historyListed ?? false;
          if (outcome.historyOnly) {
            directoryScan.value = {
              kind: "history",
              snapshotId: null,
              snapshotSha256: null,
              historyVerified: false,
              historyListed,
              historyIds,
              publishExpectation: { kind: "append" },
              canPull: false,
              message: "可从历史列表选择快照，也可以直接输入快照 ID。",
            };
            return;
          }
          directoryScan.value = {
            kind: outcome.currentConfirmed ? "ready" : "history",
            snapshotId: outcome.currentConfirmed ? outcome.snapshotId : null,
            snapshotSha256: outcome.currentConfirmed ? outcome.sha256 : null,
            historyVerified: outcome.currentConfirmed,
            historyListed,
            historyIds,
            publishExpectation: outcome.currentConfirmed
              ? { kind: "existing", snapshotId: outcome.snapshotId, sha256: outcome.sha256 }
              : null,
            canPull: outcome.currentConfirmed,
            message: outcome.currentConfirmed
              ? "当前快照可用于跨设备同步。"
              : "历史快照已保存，可按快照 ID 拉取；再次上传前请重新检查目录。",
          };
        }
      } else {
        const stats = await invokeWithCredentialSession<TGApp.App.RecordSync.ImportStats>(
          "plugin:record-sync|pull",
          {
            connection,
            snapshotId,
            adoption: null,
          },
        );
        if (isCurrent()) {
          pullStats.value = stats;
          if (source === "latest") updateLatestSnapshot(stats.source);
          setView("result");
        }
      }
    } catch (error) {
      if (!isCurrent()) return;
      if (operation === "publish") {
        if (webdavErrorCode(error) === "WEBDAV_DIRECTORY_CHANGED") {
          invalidateDirectoryScan();
          showSnackbar.error(describeWebdavFailure(error));
          return;
        }
        publishText.value = describeWebdavFailure(error);
      } else {
        pullError.value = describeWebdavFailure(error);
      }
    } finally {
      busyOperation.value = null;
    }
  }

  /**
   * 保存当前 WebDAV 地址、目录和账号。
   * @since Beta v0.14.2
   */
  function persistEndpoint(): void {
    localStorage.setItem("teyvatGuideSyncAddress", serverAddress.value.trim());
    localStorage.setItem("teyvatGuideSyncDirectory", directory.value.trim());
    localStorage.setItem("teyvatGuideSyncDirectoryPath", composeEndpoint()?.encodedDirectory ?? "");
    localStorage.setItem("teyvatGuideSyncUsername", username.value.trim());
  }

  /**
   * 尝试保存当前 WebDAV 端点设置。
   * @since Beta v0.14.2
   */
  function tryPersistEndpoint(): void {
    try {
      persistEndpoint();
    } catch {
      showSnackbar.warn("未能记住 WebDAV 地址、目录和用户名，下次需要重新填写。");
    }
  }

  return {
    ...credentials,
    testConnection,
    goToDirectoryStep,
    goBackStep,
    invalidateDirectoryScan,
    browseDirectory,
    openConflictView,
    closeHistoryView,
    showResultView,
    returnFromResult,
    refreshRemoteDirectory,
    openHistoryView,
    changeHistoryPage,
    loadHistorySummary,
    pullHistorySnapshot,
    confirmDirectory,
    checkPublish,
    adoptConflicts,
    copySnapshotId,
    resetResult,
    resetPullResult,
    sync,
  };
}

/** WebDAV 同步目录、历史与记录操作协议。 @since Beta v0.14.2 */
export type WebdavSyncActions = ReturnType<typeof createWebdavSyncActions>;
