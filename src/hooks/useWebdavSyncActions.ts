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
    loadingCountsId,
    historyMetadataError,
    historySummaryCache,
    historyPageIds,
    pullSource,
    connectionTestState,
    unsafeHttp,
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
    createConnection,
    getDirectoryConnection,
  } = state;
  const credentials = createWebdavSyncCredentials(state);
  const { isCurrentEndpoint, invokeWithCredentialSession, saveCredential } = credentials;

  /**
   * 清理当前发布/拉取结果。
   * @since Beta v0.14.2
   */
  function resetResult(): void {
    publishText.value = "";
    publication.value = null;
    conflictDecisions.value = {};
    pullStats.value = null;
    pullError.value = "";
    if (resultView.value) setView("operations");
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
    const base = parseBaseAddress(serverAddress.value);
    if (base === null) return false;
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
    if (!(await verifyConnection("continue")) || !state.canContinue.value) return;
    if (!pendingCredentialSave.value) {
      setView("directory");
      const saved = credentialStatus.value?.saved;
      // 只为未填写目录的旧配置恢复路径，不替换用户指定的同步目标。
      if (
        directory.value.trim() === "" &&
        getDirectoryConnection(directory.value) === null &&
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
            const candidate = savedUrl.pathname
              .replace(/^\/+|\/+$/g, "")
              .split("/")
              .slice(baseSegments.length)
              .map(decodeURIComponent)
              .join("/");
            if (getDirectoryConnection(candidate) === null) throw new Error("legacy-path");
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
    historyMetadataError.value = "";
    directoryScan.value = null;
    confirmedAddress.value = "";
    if (step.value === 3) setView("directory");
  }

  /**
   * 浏览远程 WebDAV 子目录。
   * @since Beta v0.14.2
   * @param path - 待浏览的目录路径
   */
  async function browseDirectory(path: string): Promise<void> {
    if (!visible.value || state.busy.value || step.value !== 2) return;
    const connection = getDirectoryConnection(path);
    if (connection === null) {
      browseError.value = "无法访问此目录；请检查路径，超出已保存地址范围时需返回连接设置。";
      return;
    }
    // 列目录失败时仍允许手动检查，但不能把上一个目录当作本次选择。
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
    if (state.busy.value || !historyView.value) return;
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
   * 对照扫描结果更新最新拉取和发布状态，按 ID 拉取的历史不随当前快照变化。
   * @since Beta v0.14.2
   * @param scan - 本次目录扫描结果
   */
  function reconcileSnapshotResult(scan: SyncDirectoryScan): void {
    const latestPull = pullSource.value === "latest" ? pullStats.value?.source : undefined;
    const published = publication.value;
    const source = latestPull ?? published;
    if (!source) return;
    const matches =
      scan.canPull &&
      scan.snapshotId === source.snapshotId &&
      scan.snapshotSha256 === source.sha256;
    if (published && confirmationPending.value) {
      // 与手动核对一致，缺少独立清单时保留历史 ID 和重试入口。
      if (matches && scan.historyVerified) {
        confirmPublication(published);
      } else {
        publishText.value = matches
          ? "当前快照内容一致，未能验证历史清单，请稍后重新核对。"
          : "未能确认上传结果为最新快照，请保留快照 ID 并稍后重新核对。";
      }
      return;
    }
    if (matches) return;
    resetResult();
    if (latestPull) showSnackbar.warn("远程快照已变化或不可用，请重新拉取后再处理冲突。");
  }

  /**
   * 只读刷新目录和当前快照；历史页同时重读当前页概要，保留手动输入的快照 ID。
   * @since Beta v0.14.2
   */
  async function refreshRemoteDirectory(): Promise<void> {
    if (!visible.value || state.busy.value || step.value !== 3 || !canUseConnection.value) return;
    const connection = getSyncConnection();
    if (connection === null) return;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    let refreshed = false;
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
      historyMetadataError.value = "";
      const pages = Math.max(1, Math.ceil(result.historyIds.length / state.historyPageSize));
      historyPage.value = Math.min(historyPage.value, pages);
      refreshed = true;
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart))
        showSnackbar.error(describeWebdavFailure(error, "刷新失败，请检查连接后重试。"));
    } finally {
      busyOperation.value = null;
    }
    if (refreshed && historyView.value && isCurrentEndpoint(panelAtStart, endpointAtStart))
      await loadHistorySummaries();
  }

  /**
   * 打开历史快照视图并载入第一页概要。
   * @since Beta v0.14.2
   */
  async function openHistoryView(): Promise<void> {
    if (state.busy.value || !canUseConnection.value) return;
    setView("history");
    historyPage.value = 1;
    await loadHistorySummaries();
  }

  /**
   * 切换历史快照分页。
   * @since Beta v0.14.2
   * @param page - 目标页码
   */
  async function changeHistoryPage(page: number): Promise<void> {
    if (state.busy.value) return;
    const pages = Math.max(
      1,
      Math.ceil((directoryScan.value?.historyIds.length ?? 0) / state.historyPageSize),
    );
    if (page < 1 || page > pages) return;
    historyPage.value = page;
    await loadHistorySummaries();
  }

  /**
   * 按批次载入当前历史页的快照概要。
   * @since Beta v0.14.2
   * @param countsId - 仅在用户查看指定快照的统计时读取完整记录
   */
  async function loadHistorySummaries(countsId?: string): Promise<void> {
    if (!visible.value || state.busy.value || !historyView.value) return;
    const snapshotIds = historyPageIds.value.filter((id) => {
      if (countsId !== undefined) return id === countsId;
      const cached = historySummaryCache.value[id];
      return cached === undefined || cached.error !== null;
    });
    historyMetadataError.value = "";
    if (snapshotIds.length === 0) return;
    const connection = getSyncConnection();
    if (connection === null) return;
    const panelAtStart = panelVersion.value;
    const endpointAtStart = endpointVersion.value;
    const pageAtStart = historyPage.value;
    busyOperation.value = "summaries";
    loadingCountsId.value = countsId ?? null;
    try {
      for (
        let offset = 0;
        offset < snapshotIds.length;
        offset += state.syncHistorySummaryBatchSize
      ) {
        const summaries = await invokeWithCredentialSession<
          Array<TGApp.App.RecordSync.SnapshotSummary>
        >("plugin:record-sync|snapshot_summaries", {
          connection,
          includeCounts: countsId !== undefined,
          snapshotIds: snapshotIds.slice(offset, offset + state.syncHistorySummaryBatchSize),
        });
        if (
          !isCurrentEndpoint(panelAtStart, endpointAtStart) ||
          !historyView.value ||
          historyPage.value !== pageAtStart
        )
          return;
        if (countsId !== undefined && summaries[0]?.error) {
          showSnackbar.error(describeWebdavFailure(summaries[0].error, "无法读取快照统计。"));
          return;
        }
        historySummaryCache.value = {
          ...historySummaryCache.value,
          ...Object.fromEntries(summaries.map((summary) => [summary.snapshotId, summary])),
        };
      }
    } catch (error) {
      if (isCurrentEndpoint(panelAtStart, endpointAtStart)) {
        if (countsId !== undefined) {
          showSnackbar.error(describeWebdavFailure(error, "无法读取快照统计。"));
        } else {
          historyMetadataError.value = describeWebdavFailure(
            error,
            "无法读取历史快照概要，请重试。",
          );
        }
      }
    } finally {
      loadingCountsId.value = null;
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
    resetResult();
    historyId.value = "";
    busyOperation.value = "scan";
    try {
      const result = await invokeWithCredentialSession<SyncDirectoryScan>(
        "plugin:record-sync|scan_directory",
        { connection },
      );
      if (!isCurrentEndpoint(panelAtStart, endpointAtStart)) return;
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
    if (!visible.value || state.busy.value || waitingForSavedPassword.value) return;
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
          adoption: { sha256, conflictBaselines, conflictRecords },
        },
      );
      if (isCurrent()) {
        pullError.value = "";
        pullStats.value = result;
        setView("result");
      }
    } catch (error) {
      if (!isCurrent()) return;
      resetResult();
      const failure = describeWebdavFailure(error, "采用失败，请检查 WebDAV 配置、网络和数据。");
      const code = webdavErrorCode(error);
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
    if (!connection) {
      resetResult();
      return;
    }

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
          text: "游戏 UID 和记录会保存到你指定的 WebDAV 目录。",
          confirmLabel: "确定",
        });
        if (!confirmed || !isCurrent()) return;
      }

      resetResult();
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
          directoryScan.value = {
            kind: outcome.currentConfirmed ? "ready" : "history",
            snapshotId: outcome.currentConfirmed ? outcome.snapshotId : null,
            snapshotSha256: outcome.currentConfirmed ? outcome.sha256 : null,
            historyVerified: outcome.currentConfirmed,
            historyListed: directoryScan.value?.historyListed ?? false,
            historyIds: outcome.unchanged
              ? (directoryScan.value?.historyIds ?? [])
              : [
                  outcome.snapshotId,
                  ...(directoryScan.value?.historyIds ?? []).filter(
                    (id) => id !== outcome.snapshotId,
                  ),
                ],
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
    loadHistorySummaries,
    pullHistorySnapshot,
    confirmDirectory,
    checkPublish,
    adoptConflicts,
    copySnapshotId,
    resetResult,
    sync,
  };
}

/** WebDAV 同步目录、历史与记录操作协议。 @since Beta v0.14.2 */
export type WebdavSyncActions = ReturnType<typeof createWebdavSyncActions>;
