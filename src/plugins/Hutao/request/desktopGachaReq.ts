/**
 * 胡桃通行证桌面授权祈愿请求。
 * @since Beta v0.14.2
 */

import useHutaoStore from "@store/hutao.js";

/**
 * 判断云端 JSON 对象。
 * @since Beta v0.14.2
 * @param value - 外部响应
 * @returns 是否为非空对象
 */
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/**
 * 记录 ID 和分页游标必须保留原始十进制精度。
 * @since Beta v0.14.2
 * @param value - 云端标识
 * @returns 是否为十进制字符串
 */
function isDecimalString(value: unknown): value is string {
  return typeof value === "string" && /^\d{1,20}$/.test(value);
}

/**
 * 校验备份入口。
 * @since Beta v0.14.2
 * @param value - 云端备份概要
 * @returns 是否可供 UID 选择
 */
function isEntry(value: unknown): value is TGApp.Plugins.Hutao.DesktopGacha.EntryItem {
  return (
    isRecord(value) &&
    isDecimalString(value.Uid) &&
    typeof value.ItemCount === "number" &&
    Number.isSafeInteger(value.ItemCount) &&
    value.ItemCount >= 0 &&
    typeof value.Excluded === "boolean"
  );
}

/**
 * 在写入本地数据库前校验记录的关键字段。
 * @since Beta v0.14.2
 * @param value - 云端记录
 * @returns 是否为带时区和精确 ID 的祈愿记录
 */
function isGachaLog(value: unknown): value is TGApp.Plugins.Hutao.DesktopGacha.GachaLog {
  return (
    isRecord(value) &&
    isDecimalString(value.Id) &&
    Number.isSafeInteger(value.GachaType) &&
    Number.isSafeInteger(value.QueryType) &&
    typeof value.ItemId === "number" &&
    Number.isSafeInteger(value.ItemId) &&
    value.ItemId > 0 &&
    typeof value.Time === "string" &&
    /(?:Z|[+-]\d\d:\d\d)$/.test(value.Time) &&
    Number.isFinite(Date.parse(value.Time))
  );
}

/**
 * 获取当前通行证的祈愿备份入口。
 * @since Beta v0.14.2
 * @returns 祈愿备份入口
 */
async function entry(): Promise<TGApp.Plugins.Hutao.DesktopGacha.EntryRes> {
  const payload = await useHutaoStore().requestDesktop<unknown>({ action: "entries" });
  if (!Array.isArray(payload) || !payload.every(isEntry)) {
    throw new Error("胡桃云祈愿入口响应格式无效");
  }
  return payload;
}

/**
 * 分页读取当前账号的祈愿记录。
 * @since Beta v0.14.2
 * @param uid - 游戏 UID
 * @param beforeId - 下一页游标
 * @returns 一页祈愿记录
 */
async function records(
  uid: string,
  beforeId?: string,
): Promise<TGApp.Plugins.Hutao.DesktopGacha.RecordsRes> {
  const payload = await useHutaoStore().requestDesktop<unknown>({
    action: "records",
    uid,
    beforeId,
  });
  if (!isRecord(payload) || !Array.isArray(payload.Items) || !payload.Items.every(isGachaLog)) {
    throw new Error("胡桃云祈愿记录响应格式无效");
  }
  const cursor = payload.NextBeforeId ?? null;
  if (cursor !== null && (!isDecimalString(cursor) || payload.Items.length === 0)) {
    throw new Error("胡桃云祈愿分页游标格式无效");
  }
  return { Items: payload.Items, NextBeforeId: cursor };
}

/**
 * 上传一批祈愿记录。
 * @since Beta v0.14.2
 * @param data - 上传数据，单次最多 5,000 条
 * @returns 本次新增记录数
 */
async function upload(
  data: TGApp.Plugins.Hutao.DesktopGacha.UploadData,
): Promise<TGApp.Plugins.Hutao.DesktopGacha.UploadRes> {
  if (data.Items.length < 1 || data.Items.length > 5000) {
    throw new Error("胡桃云单次可上传 1 至 5,000 条祈愿记录");
  }
  const payload = await useHutaoStore().requestDesktop<unknown>({ action: "upload", data });
  if (
    !isRecord(payload) ||
    typeof payload.saveCount !== "number" ||
    !Number.isSafeInteger(payload.saveCount) ||
    payload.saveCount < 0 ||
    payload.saveCount > data.Items.length
  ) {
    throw new Error("胡桃云上传响应格式无效");
  }
  return { saveCount: payload.saveCount };
}

/**
 * 删除当前通行证指定 UID 的全部云端祈愿记录。
 * @since Beta v0.14.2
 * @param uid - 游戏 UID
 */
async function deleteRecords(uid: string): Promise<void> {
  if (!isDecimalString(uid)) throw new Error("胡桃云 UID 格式无效");
  await useHutaoStore().requestDesktop<null>({ action: "delete", uid });
}

const GachaReq = {
  entry,
  records,
  upload,
  delete: deleteRecords,
};

export default GachaReq;
