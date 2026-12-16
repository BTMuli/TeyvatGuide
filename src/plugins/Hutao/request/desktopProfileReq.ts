/**
 * 胡桃云桌面授权通行证资料。
 * @since Beta v0.14.2
 */

import useHutaoStore from "@store/hutao.js";

/**
 * 判断云端对象。
 * @since Beta v0.14.2
 * @param value - 外部响应
 * @returns 是否为非空对象
 */
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/**
 * 校验个人资料与 GitHub 绑定状态。
 * @since Beta v0.14.2
 * @param value - 云端资料
 * @returns 是否为有效的通行证资料
 */
function isProfile(value: unknown): value is TGApp.Plugins.Hutao.Account.Profile {
  if (
    !isRecord(value) ||
    !(typeof value.email === "string" || value.email === null) ||
    typeof value.emailVerified !== "boolean" ||
    typeof value.githubLinked !== "boolean"
  ) {
    return false;
  }
  if (value.githubAccount === null) return value.githubLinked === false;
  return (
    value.githubLinked === true &&
    isRecord(value.githubAccount) &&
    typeof value.githubAccount.username === "string"
  );
}

/**
 * 读取当前通行证的个人资料。
 * @since Beta v0.14.2
 * @returns 个人资料
 */
async function read(): Promise<TGApp.Plugins.Hutao.Account.Profile> {
  const profile = await useHutaoStore().requestDesktop<unknown>({ action: "profile" });
  if (!isProfile(profile)) throw new Error("胡桃云个人资料响应格式无效");
  return profile;
}

const ProfileReq = { read };

export default ProfileReq;
