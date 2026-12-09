/**
 * 帖子分享图的转发上报
 * @since Beta v0.14.2
 */
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useUserStore from "@store/user.js";
import { hasSTokenCredentials } from "@utils/account/accountCookie.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { reactive } from "vue";

const pending = new Set<string>();
const reported = reactive(new Set<string>());

function shareKey(postId: string, uid?: string | number): string {
  return `${uid ?? "guest"}:${postId}`;
}

/**
 * 查询当前会话是否已成功上报这篇帖子的转发。
 * @since Beta v0.14.2
 * @param postId - 帖子 ID
 * @returns 是否已上报；无痕模式返回 false
 */
export function hasReportedPostShare(postId: string): boolean {
  if (useAppStore().incognito) return false;
  const cookie = useUserStore().cookie;
  const uid = cookie && hasSTokenCredentials(cookie) ? cookie.stuid : undefined;
  return reported.has(shareKey(postId, uid));
}

/**
 * 非无痕模式下为当前会话未上报过的帖子发起转发上报。
 * @since Beta v0.14.2
 * @param postId - 帖子 ID
 * @returns 上报结束时完成，不阻塞本地分享图生成
 */
export async function reportPostShare(postId: string): Promise<void> {
  if (useAppStore().incognito) return;
  const cookie = useUserStore().cookie;
  const auth =
    cookie && hasSTokenCredentials(cookie)
      ? { stuid: cookie.stuid, stoken: cookie.stoken, mid: cookie.mid }
      : undefined;
  const key = shareKey(postId, auth?.stuid);
  if (reported.has(key) || pending.has(key)) return;
  pending.add(key);
  try {
    const resp = await postReq.share(postId, auth);
    if (resp.retcode !== 0) throw new Error(`[${resp.retcode}] ${resp.message}`);
    reported.add(key);
  } catch (e) {
    await TGLogger.Warn(`[PostShare][${postId}] 转发上报失败：${TGHttps.getErrMsg(e)}`);
    return;
  } finally {
    pending.delete(key);
  }
}
