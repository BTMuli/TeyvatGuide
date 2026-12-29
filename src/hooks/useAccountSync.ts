/**
 * 米游社账号快照只由主窗口写入，其他同源窗口跟随当前身份。
 * @since Beta v0.14.4
 */
import TSUserAccount from "@Sqlm/userAccount.js";
import useUserStore from "@store/user.js";
import { normalizeAccountCookie } from "@utils/account/accountCookie.js";
import TGLogger from "@utils/system/TGLogger.js";
import { onScopeDispose, type Ref, watch } from "vue";

const storageKey = "curAccount";

/**
 * 兼容旧版 Pinia 保存的账号快照。
 * @since Beta v0.14.4
 */
type AccountSnapshot = {
  uid?: string;
  cookie?: TGApp.App.Account.Cookie;
  briefInfo: TGApp.App.Account.BriefInfo;
  account: TGApp.Sqlite.Account.Game;
};

/**
 * 读取共享存储，避免排队中的旧事件恢复已退出的账号。
 * @since Beta v0.14.4
 * @returns 已序列化的账号快照
 */
function readSnapshot(): string | null {
  try {
    return window.localStorage.getItem(storageKey);
  } catch {
    return null;
  }
}

/**
 * 兼容旧字段，拒绝凭据与资料指向不同账号的快照。
 * @since Beta v0.14.4
 * @param raw - 已序列化的账号快照
 * @returns 当前可用的账号快照
 */
function parseSnapshot(raw: string | null): AccountSnapshot | undefined {
  try {
    if (!raw) return;
    const data: AccountSnapshot = JSON.parse(raw);
    if (!data.uid || !data.cookie || data.briefInfo?.uid !== data.uid) return;
    const cookie = normalizeAccountCookie(data.cookie);
    if ([cookie.account_id_v2, cookie.ltuid_v2, cookie.stuid].some((id) => id && id !== data.uid)) {
      return;
    }
    return { ...data, cookie };
  } catch {
    return;
  }
}

/**
 * 主窗口保留原有 curAccount 格式供回复等操作校验。存储写入失败时仅通知同源
 * 子窗口所选 UID，由子窗口精确查询本地数据库，不通过消息传输登录凭据。
 * @since Beta v0.14.4
 * @param main - 是否为主窗口
 * @param ready - 主窗口完成 SQLite 恢复后才开始发布
 */
export function useAccountSync(main: boolean, ready: Readonly<Ref<boolean>>): void {
  const user = useUserStore();
  let channel: BroadcastChannel | undefined;
  try {
    channel = new BroadcastChannel("tg-account");
  } catch {
    // 部分 WebView 禁用广播通道，仍可通过 storage 事件同步。
  }
  let revision = 0;
  let lastSnapshot: string | null | undefined;

  /**
   * 完整替换快照，确保退出时同时清空 Cookie、个人资料和角色。
   * @since Beta v0.14.4
   */
  function readCurrent(): void {
    const raw = readSnapshot();
    if (raw === lastSnapshot) return;
    lastSnapshot = raw;
    revision++;
    const snapshot = parseSnapshot(raw);
    if (!snapshot?.uid || !snapshot.cookie) {
      user.setAccount();
      return;
    }
    user.setAccount(
      { uid: snapshot.uid, cookie: snapshot.cookie, brief: snapshot.briefInfo },
      snapshot.account,
    );
  }

  readCurrent();
  onScopeDispose(() => {
    revision++;
    channel?.close();
  });

  if (main) {
    let storageFailed = false;
    const notifySelection = () => channel?.postMessage(user.uid ?? null);
    if (channel) {
      channel.onmessage = (event: MessageEvent<unknown>) => {
        if (event.data === "request" && ready.value && storageFailed) notifySelection();
      };
    }
    watch(
      [
        ready,
        (): AccountSnapshot => ({
          uid: user.uid,
          briefInfo: user.briefInfo,
          cookie: user.cookie,
          account: user.account,
        }),
      ],
      ([initialized, snapshot]) => {
        if (!initialized) return;
        try {
          if (user.isLogin) {
            const raw = JSON.stringify(snapshot);
            window.localStorage.setItem(storageKey, raw);
            if (readSnapshot() !== raw) throw new Error("账号快照写入未生效");
          } else {
            window.localStorage.removeItem(storageKey);
          }
          storageFailed = false;
          channel?.postMessage("reload");
        } catch {
          if (!storageFailed) void TGLogger.Warn("[账号] 无法保存登录快照，子窗口将从数据库读取");
          storageFailed = true;
          try {
            window.localStorage.removeItem(storageKey);
          } catch {
            // 存储完全不可用时由广播通知子窗口。
          }
          notifySelection();
        }
      },
      { deep: true },
    );
    return;
  }

  let usingDatabase = false;
  const onStorage = (event: StorageEvent) => {
    if (!usingDatabase && (event.key === storageKey || event.key === null)) readCurrent();
  };
  window.addEventListener("storage", onStorage);
  onScopeDispose(() => window.removeEventListener("storage", onStorage));

  if (!channel) return;
  channel.onmessage = async ({ data }: MessageEvent<unknown>) => {
    if (data === "reload") {
      usingDatabase = false;
      return readCurrent();
    }
    if (data !== null && (typeof data !== "string" || !/^\d+$/.test(data))) return;
    usingDatabase = true;
    lastSnapshot = undefined;
    const current = ++revision;
    if (user.uid !== data) user.setAccount();
    if (data === null) return;
    try {
      const saved = await TSUserAccount.account.getAccount(data);
      if (current !== revision) return;
      if (!saved) return user.setAccount();
      const role = await TSUserAccount.game.getCurAccount(data);
      if (current === revision) user.setAccount(saved, role);
    } catch {
      if (current !== revision) return;
      user.setAccount();
      await TGLogger.Warn("[账号] 子窗口读取当前账号失败");
    }
  };
  channel.postMessage("request");
}
