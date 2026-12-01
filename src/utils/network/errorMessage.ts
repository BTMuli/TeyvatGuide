/**
 * 网络错误信息格式化
 * @since Beta v0.14.2
 */

type HttpError = {
  /** HTTP 状态码 */
  status?: number;
  /** HTTP 状态文本 */
  statusText?: string;
  /** 错误信息 */
  message: string;
};

function isHttpError(error: unknown): error is HttpError {
  return (
    typeof error === "object" &&
    error !== null &&
    "message" in error &&
    typeof error.message === "string"
  );
}

/**
 * 获取错误信息
 * @since Beta v0.14.2
 * @param error - 错误对象
 * @returns 错误信息
 */
export function getErrorMessage(error: unknown): string {
  if (isHttpError(error)) {
    return error.status ? `[${error.status}] ${error.statusText}` : error.message;
  }
  return String(error);
}
