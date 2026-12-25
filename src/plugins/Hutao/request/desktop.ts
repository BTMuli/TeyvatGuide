/**
 * 胡桃云桌面授权的主窗口调用边界。
 * @since Beta v0.14.4
 */

import useAppStore from "@store/app.js";
import { invoke } from "@tauri-apps/api/core";

/** 待线上服务部署删除接口且本应用获批 gacha.delete 后启用。 */
export const HUTAO_DELETE_ENABLED = false;

/**
 * 原生端允许访问的胡桃云资源。
 * @since Beta v0.14.2
 */
export type DesktopResource =
  | { action: "me" | "profile" | "entries" | "uploadStatus" }
  | { action: "delete"; uid: string }
  | { action: "records"; uid: string; beforeId?: string }
  | { action: "upload"; data: TGApp.Plugins.Hutao.DesktopGacha.UploadData };

/**
 * 从原生端读取明确的限流等待时间。
 * @since Beta v0.14.2
 * @param error - 令牌端点返回的错误
 * @returns 等待秒数
 */
export function retrySeconds(error: unknown): number | undefined {
  if (typeof error !== "string") return undefined;
  const match = /^HUTAO_RETRY:(\d+)$/.exec(error);
  return match ? Number(match[1]) : undefined;
}

/**
 * 统一转换原生端返回的授权错误。
 * @since Beta v0.14.4
 * @param error - 原生端错误
 * @returns 可展示的错误信息
 */
export function desktopError(error: unknown): Error {
  if (error instanceof Error) return error;
  const seconds = retrySeconds(error);
  if (seconds !== undefined) return new Error(`胡桃云请求过于频繁，请在 ${seconds} 秒后重试`);
  return new Error(
    typeof error === "string"
      ? error.replace(/^HUTAO_(?:REAUTH|REFRESH_RETRY):/, "")
      : "胡桃云请求失败",
  );
}

/**
 * 使用浏览器授权码或当前刷新令牌取得下一组凭据。
 * @since Beta v0.14.2
 * @param refreshToken - 省略时发起浏览器登录
 * @param allowDelete - 仅在用户发起删除操作时请求额外权限
 * @returns 桌面应用凭据和实际获授的删除权限
 */
export async function exchangeDesktop(
  refreshToken?: string,
  allowDelete: boolean = false,
): Promise<TGApp.Plugins.Hutao.Account.LoginRes> {
  const useProxy = useAppStore().useProxy;
  if (refreshToken === undefined) return await invoke("hutao_login", { useProxy, allowDelete });
  return await invoke("hutao_refresh", { refreshToken, useProxy });
}

/**
 * 取消尚未完成的浏览器授权。
 * @since Beta v0.14.2
 */
export async function cancelDesktopLogin(): Promise<void> {
  await invoke("hutao_cancel_login");
}

/**
 * 使用指定访问令牌请求已获批的资源。
 * @since Beta v0.14.2
 * @param request - 资源操作与参数
 * @param accessToken - 当前授权的访问令牌
 * @returns 原生端返回的资源
 */
export async function desktopRequest<T>(request: DesktopResource, accessToken: string): Promise<T> {
  return await invoke<T>("hutao_request", {
    request,
    accessToken,
    useProxy: useAppStore().useProxy,
  });
}
