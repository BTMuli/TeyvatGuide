/**
 * 通过浏览器授权同步胡桃云祈愿记录。
 * @since Beta v0.14.2
 */

import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import DesktopGachaReq from "@Hutao/request/desktopGachaReq.js";
import TSUserGacha from "@Sqlm/userGacha.js";
import useHutaoStore from "@store/hutao.js";
import fmtUtil from "@utils/display/fmtUtil.js";
import { maskUidTail } from "@utils/display/TGUid.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import type { Ref } from "vue";

import { AppCalendarData } from "@/data/index.js";

/**
 * 祈愿页的元数据和刷新操作。
 * @since Beta v0.14.2
 */
type DesktopGachaDeps = {
  /** Yatta 元数据缓存 */
  yattaData: Ref<Array<TGApp.Plugins.Yatta.ConvertData>>;
  /** 拉取 Yatta 元数据 */
  loadYatta: () => Promise<void>;
  refreshRecords: () => Promise<void>;
};

/**
 * 创建胡桃云祈愿数据同步。
 * @since Beta v0.14.2
 * @param deps - 共享状态依赖与跨域回调
 * @returns 浏览器授权的祈愿上传与下载操作
 */
export function useHutaoDesktopGacha(deps: DesktopGachaDeps) {
  const { yattaData, loadYatta } = deps;

  const hutaoStore = useHutaoStore();

  /**
   * 将本地记录转换为胡桃通行证上传格式。
   * @since Beta v0.14.2
   * @param record - 本地祈愿记录
   * @returns 胡桃祈愿记录
   */
  function toHutaoRecord(
    record: TGApp.Sqlite.Gacha.Gacha,
  ): TGApp.Plugins.Hutao.DesktopGacha.GachaLog {
    return {
      GachaType: Number(record.gachaType),
      QueryType: Number(record.gachaType) === 400 ? 301 : Number(record.uigfType),
      ItemId: Number(record.itemId),
      Time: fmtUtil.toTimeStr(record.time),
      Id: record.id,
    };
  }

  /**
   * 上传祈愿数据至胡桃云。
   * @since Beta v0.14.2
   * @param uids - 选中的 UID 列表
   */
  async function handleHutaoUpload(uids: Array<string>): Promise<void> {
    if (uids.length === 0) {
      showSnackbar.warn("没有选中的UID");
      return;
    }
    if (!hutaoStore.isLogin) return;
    const id = hutaoStore.sessionId;
    await showLoading.start("正在上传至胡桃云", "正在检查上传资格");
    let savedCount = 0;
    try {
      const canUpload = await hutaoStore.checkDesktopUpload();
      if (canUpload === false) {
        showSnackbar.warn("当前胡桃云账号没有祈愿上传权益");
        return;
      }
      let attemptedCount = 0;
      for (const uid of uids) {
        const records = (await TSUserGacha.record.all(uid)).map(toHutaoRecord);
        attemptedCount += records.length;
        for (let offset = 0; offset < records.length; offset += 5000) {
          const items = records.slice(offset, offset + 5000);
          await showLoading.update(
            `正在上传UID:${maskUidTail(uid)}（${Math.min(offset + items.length, records.length)}/${records.length}）`,
          );
          if (id !== hutaoStore.sessionId) throw new Error("胡桃云账号已变更");
          const result = await DesktopGachaReq.upload({ Uid: uid, Items: items });
          savedCount += result.saveCount;
        }
      }
      showSnackbar.success(`上传完成：${savedCount} 条新增，共处理 ${attemptedCount} 条`);
    } catch (e) {
      const errMsg = TGHttps.getErrMsg(e);
      showSnackbar.error(`上传中断，已新增 ${savedCount} 条。${errMsg}`);
      await TGLogger.Error(`[Gacha][handleHutaoUpload] 上传异常：${errMsg}`);
    } finally {
      await showLoading.end();
    }
  }

  /**
   * 读取一个 UID 的完整云端祈愿记录。
   * @since Beta v0.14.2
   * @param uid - 游戏 UID
   * @param id - 发起操作的会话
   * @returns 完整祈愿记录
   */
  async function readAllRecords(
    uid: string,
    id: number,
  ): Promise<Array<TGApp.Plugins.Hutao.DesktopGacha.GachaLog>> {
    const records: Array<TGApp.Plugins.Hutao.DesktopGacha.GachaLog> = [];
    let beforeId: string | undefined;
    while (true) {
      if (id !== hutaoStore.sessionId) throw new Error("胡桃云账号已变更");
      const page = await DesktopGachaReq.records(uid, beforeId);
      records.push(...page.Items);
      if (page.NextBeforeId === null) return records;
      if (beforeId !== undefined && BigInt(page.NextBeforeId) >= BigInt(beforeId)) {
        throw new Error("胡桃云分页游标未递减");
      }
      beforeId = page.NextBeforeId;
    }
  }

  /**
   * 将云端记录转换为本地 UIGF 记录。
   * @since Beta v0.14.2
   * @param item - 胡桃云祈愿记录
   * @returns 转换后的 UIGF 记录
   */
  async function toUigfRecord(
    item: TGApp.Plugins.Hutao.DesktopGacha.GachaLog,
  ): Promise<TGApp.Plugins.UIGF.GachaItem> {
    const itemId = item.ItemId.toString();
    const local = AppCalendarData.find((i) => i.id.toString() === itemId);
    if (!local && yattaData.value.length === 0) await loadYatta();
    const found = local ?? yattaData.value.find((i) => i.id.toString() === itemId);
    if (!found) throw new Error(`无法找到祈愿物品 ${itemId} 的元数据`);
    return {
      gacha_type: item.GachaType.toString(),
      item_id: itemId,
      count: "1",
      time: fmtUtil.formatTime(item.Time),
      name: found.name,
      item_type: "itemType" in found ? found.itemType : found.type,
      rank_type: found.star.toString(),
      id: item.Id,
      uigf_gacha_type: item.QueryType.toString(),
    };
  }

  /**
   * 从胡桃云下载完整祈愿数据。
   * @since Beta v0.14.2
   * @param uids - 选中的 UID 列表
   */
  async function handleHutaoDownload(uids: Array<string>): Promise<void> {
    if (uids.length === 0) {
      showSnackbar.warn("没有选中的UID");
      return;
    }
    if (!hutaoStore.isLogin) return;
    const id = hutaoStore.sessionId;
    await showLoading.start("正在下载胡桃云祈愿记录");
    let successCount = 0;
    let downloadError: string | undefined;
    let refreshError: string | undefined;
    try {
      for (const uid of uids) {
        await showLoading.update(`正在读取UID:${maskUidTail(uid)}`);
        const records = await readAllRecords(uid, id);
        const uigfList: Array<TGApp.Plugins.UIGF.GachaItem> = [];
        for (const record of records) {
          uigfList.push(await toUigfRecord(record));
        }
        await showLoading.update(`正在写入UID:${maskUidTail(uid)}（${uigfList.length}条）`);
        if (id !== hutaoStore.sessionId) throw new Error("胡桃云账号已变更");
        await TSUserGacha.mergeUIGF(uid, uigfList, true);
        successCount += 1;
      }
    } catch (error) {
      downloadError = TGHttps.getErrMsg(error);
    } finally {
      try {
        if (successCount > 0) await deps.refreshRecords();
      } catch (error) {
        refreshError = TGHttps.getErrMsg(error);
      } finally {
        await showLoading.end();
      }
    }
    const result =
      downloadError === undefined
        ? `下载完成：${successCount} 个 UID`
        : `下载中断，已写入 ${successCount} 个 UID。${downloadError}`;
    if (downloadError === undefined && refreshError === undefined) {
      showSnackbar.success(result);
      return;
    }
    const message =
      refreshError === undefined ? result : `${result}。刷新列表失败：${refreshError}`;
    showSnackbar.error(message, 4000);
    await TGLogger.Error(`[Gacha][handleHutaoDownload] ${message}`);
  }

  /**
   * 永久删除单个 UID 的全部云端祈愿记录。
   * @since Beta v0.14.2
   * @param uids - 选择的 UID，删除模式只接受一个
   */
  async function handleHutaoDelete(uids: Array<string>): Promise<void> {
    if (uids.length !== 1) {
      showSnackbar.warn("删除操作一次只能选择一个UID");
      return;
    }
    if (!hutaoStore.isLogin) return;
    const id = hutaoStore.sessionId;
    const [uid] = uids;
    const confirmed = await showDialog.check(
      "确认永久删除云端祈愿记录？",
      `UID ${uid} 的全部云端记录都会被删除，包括胡桃和其他应用上传的记录。此操作无法撤销。`,
    );
    if (!confirmed || id !== hutaoStore.sessionId) return;
    await showLoading.start("正在删除胡桃云祈愿记录");
    try {
      if (id !== hutaoStore.sessionId) return;
      await DesktopGachaReq.delete(uid);
      showSnackbar.success(`已删除 UID ${uid} 的云端祈愿记录`);
    } catch (error) {
      const errMsg = TGHttps.getErrMsg(error);
      showSnackbar.error(`删除 UID ${uid} 的云端祈愿记录失败：${errMsg}`);
      await TGLogger.Error(`[Gacha][handleHutaoDelete] 删除异常：${errMsg}`);
    } finally {
      await showLoading.end();
    }
  }

  return {
    upload: handleHutaoUpload,
    download: handleHutaoDownload,
    delete: handleHutaoDelete,
  };
}
