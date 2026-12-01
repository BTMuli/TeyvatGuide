/**
 * 展示格式化工具（无 date-fns 依赖）
 * @since Beta v0.14.2
 */

/**
 * 按四位一组格式化数字。
 * @since Beta v0.14.2
 * @param value - 待格式化的数字
 * @returns 使用半角逗号按四位分组的数字字符串
 */
export function formatNumber(value: number): string {
  const [integer, decimal] = value.toString().split(".");
  const sign = integer.startsWith("-") ? "-" : "";
  const digits = sign.length > 0 ? integer.slice(1) : integer;
  const grouped = digits.replace(/\B(?=(\d{4})+(?!\d))/g, ",");
  return decimal === undefined ? `${sign}${grouped}` : `${sign}${grouped}.${decimal}`;
}

/**
 * 时间戳转换为时间字符串
 * @since Beta v0.14.2
 * @param time - 时间戳（毫秒）
 * @returns 时间字符串 d天 hh:mm:ss
 */
export function formatRemainingTime(time: number): string {
  const day = Math.floor(time / (24 * 3600 * 1000));
  const hour = Math.floor((time % (24 * 3600 * 1000)) / (3600 * 1000));
  const minute = Math.floor((time % (3600 * 1000)) / (60 * 1000));
  const second = Math.floor((time % (60 * 1000)) / 1000);
  return `${day === 0 ? "" : `${day}天 `}${hour.toFixed(0).padStart(2, "0")}:${minute
    .toFixed(0)
    .padStart(2, "0")}:${second.toFixed(0).padStart(2, "0")}`;
}

/**
 * 时间戳转换为日期
 * @since Beta v0.14.2
 * @param timestamp - 时间戳（毫秒）
 * @returns 日期 2021-01-01 00:00:00
 */
export function formatDateTime(timestamp: number): string {
  const date = new Date(timestamp);
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  const hour = String(date.getHours()).padStart(2, "0");
  const minute = String(date.getMinutes()).padStart(2, "0");
  const second = String(date.getSeconds()).padStart(2, "0");
  return `${year}-${month}-${day} ${hour}:${minute}:${second}`;
}

/**
 * 获取相近时间
 * @since Beta v0.14.2
 * @remarks
 * - 如果是今天，只显示 hh:mm
 * - 如果是今年，显示 MM-dd
 * - 否则显示 yyyy-MM-dd
 *
 * @param timestamp - 时间戳（秒）
 * @returns 相近时间
 */
export function formatNearTime(timestamp: number): string {
  const date = new Date(timestamp * 1000);
  const now = new Date();
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  const hour = String(date.getHours()).padStart(2, "0");
  const minute = String(date.getMinutes()).padStart(2, "0");
  if (
    now.getFullYear() === year &&
    now.getMonth() === date.getMonth() &&
    now.getDate() === date.getDate()
  ) {
    return `${hour}:${minute}`;
  }
  if (now.getFullYear() === year) return `${month}-${day}`;
  return `${year}-${month}-${day}`;
}

/**
 * byte 转成 KB MB GB
 * @since Beta v0.14.2
 * @param bytes - 字节数
 * @returns KB MB GB
 */
export function formatByteSize(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${(bytes / Math.pow(k, i)).toFixed(2)} ${sizes[i]}`;
}

/**
 * 获取视频时长
 * @since Beta v0.14.2
 * @param durationMill - 视频时长（毫秒）
 * @returns 视频时长
 */
export function formatVideoDuration(durationMill: number): string {
  const duration = Math.floor(durationMill / 1000);
  const seconds = duration % 60;
  const minutes = Math.floor(duration / 60) % 60;
  const hours = Math.floor(duration / 3600);
  let result = "";
  if (hours > 0) result += `${hours.toString().padStart(2, "0")}:`;
  result += `${minutes.toString().padStart(2, "0")}:`;
  result += `${seconds.toString().padStart(2, "0")}`;
  return result;
}
