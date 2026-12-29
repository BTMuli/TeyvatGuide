/**
 * 用户账户模块
 * @since Beta v0.14.4
 */

import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import { path } from "@tauri-apps/api";
import { formatAccountCookie, normalizeAccountCookie } from "@utils/account/accountCookie.js";
import { formatDateTime } from "@utils/display/fmtLite.js";
import { maskUidTail } from "@utils/display/TGUid.js";
import { getErrorMessage } from "@utils/network/errorMessage.js";
import appFs from "@utils/system/appFs.js";
import TGLogger from "@utils/system/TGLogger.js";

import TGSqlite from "../index.js";

/**
 * 数据库转成可用数据
 * @since Beta v0.13.2
 * @param data - 用户数据
 * @returns 解析后的数据
 */
function parseUser(data: TGApp.Sqlite.Account.User): TGApp.App.Account.User {
  return {
    uid: data.uid,
    brief: JSON.parse(data.brief),
    cookie: normalizeAccountCookie(JSON.parse(data.cookie)),
    updated: data.updated,
  };
}

/**
 * 转成数据库数据方便存储
 * @since Beta v0.6.0
 * @param data - 用户数据
 * @returns 数据库存储数据
 */
function transUser(data: TGApp.App.Account.User): TGApp.Sqlite.Account.User {
  return {
    uid: data.uid,
    brief: JSON.stringify(data.brief),
    cookie: JSON.stringify(data.cookie),
    updated: formatDateTime(Date.now()),
  };
}

/**
 * 获取所有用户数据
 * @since Beta v0.6.0
 * @returns 用户数据列表
 */
async function getAllAccount(): Promise<Array<TGApp.App.Account.User>> {
  const db = await TGSqlite.getDB();
  const res = await db.select<Array<TGApp.Sqlite.Account.User>>("SELECT * FROM UserAccount;");
  return res.map(parseUser);
}

/**
 * 优先恢复上次选中的米社账号，回退时优先选择绑定原神角色的账号。
 * @since Beta v0.14.4
 * @param preferredUid - 上次选中的米社 UID
 * @returns 可恢复的账号，没有匹配项时返回 false
 */
async function getRestorableAccount(
  preferredUid?: string,
): Promise<TGApp.App.Account.User | false> {
  const db = await TGSqlite.getDB();
  const rows = await db.select<Array<TGApp.Sqlite.Account.User>>(
    `SELECT u.* FROM UserAccount u
     ORDER BY (u.uid = $1) DESC,
              EXISTS (SELECT 1 FROM GameAccount g WHERE g.uid = u.uid AND g.gameBiz = $2) DESC,
              u.updated DESC, u.uid
     LIMIT 1;`,
    [preferredUid ?? null, "hk4e_cn"],
  );
  return rows.length > 0 ? parseUser(rows[0]) : false;
}

/**
 * 获取所有UID
 * @since Beta v0.6.0
 * @returns uid 列表
 */
async function getAllAccountId(): Promise<Array<string>> {
  const db = await TGSqlite.getDB();
  type resType = Array<{ uid: string }>;
  const res = await db.select<resType>("SELECT DISTINCT uid FROM GameAccount;");
  return res.map((account) => account.uid);
}

/**
 * 获取指定用户数据
 * @since Beta v0.6.0
 * @param uid - 用户UID
 * @returns 用户数据
 */
async function getUserAccount(uid: string): Promise<TGApp.App.Account.User | false> {
  const db = await TGSqlite.getDB();
  const res = await db.select<Array<TGApp.Sqlite.Account.User>>(
    "SELECT * FROM UserAccount WHERE uid = ?",
    [uid],
  );
  if (res.length === 0) return false;
  return parseUser(res[0]);
}

/**
 * 更新用户数据
 * @since Beta v0.9.5
 * @param data - 用户cookie
 * @returns 无返回值
 */
async function saveAccount(data: TGApp.App.Account.User): Promise<void> {
  const db = await TGSqlite.getDB();
  const user = transUser(data);
  await db.execute(
    `INSERT INTO UserAccount(uid, cookie, brief, updated)
     VALUES ($1, $2, $3, $4)
     ON CONFLICT(uid) DO UPDATE
         SET cookie  = $2,
             brief   = $3,
             updated = $4`,
    [user.uid, user.cookie, user.brief, user.updated],
  );
}

/**
 * 只刷新现有账号，避免在请求结束后重新插入已退出的账号。
 * @since Beta v0.14.4
 * @param uid - 用户 UID
 * @param cookie - 用户 Cookie
 * @param brief - 同时刷新的用户资料
 * @returns 无返回值
 */
async function saveCookie(
  uid: string,
  cookie: TGApp.App.Account.Cookie,
  brief?: TGApp.App.Account.BriefInfo,
): Promise<void> {
  const db = await TGSqlite.getDB();
  const result = await db.execute(
    "UPDATE UserAccount SET cookie = $1, updated = $2, brief = COALESCE($3, brief) WHERE uid = $4;",
    [JSON.stringify(cookie), formatDateTime(Date.now()), brief ? JSON.stringify(brief) : null, uid],
  );
  if (result.rowsAffected !== 1) {
    throw new Error("更新账号 Cookie 失败，账号不存在或已变更");
  }
}

/**
 * 检测并更新过期凭据，保存成功后通知调用方同步当前账号。
 * @since Beta v0.14.4
 * @param onUpdated - 账号刷新完成回调
 * @returns 无返回值
 */
async function updateAllAccountCk(
  onUpdated: (user: TGApp.App.Account.User) => void,
): Promise<void> {
  const accounts = await getAllAccount();
  const checkTime = 5 * 24 * 3600 * 1000;
  let cnt = 0;
  for (const account of accounts) {
    const diffTime = Date.now() - new Date(account.updated).getTime();
    if (diffTime > checkTime) {
      await showLoading.start(
        `更新${maskUidTail(account.uid)}Cookie`,
        `上次更新:${account.updated}`,
      );
      await TGLogger.Info(`更新${account.uid}Cookie，上次更新:${account.updated}`);
      const update = await updateAccountCk(account);
      if (update) {
        onUpdated(update);
        showSnackbar.success(`成功更新${maskUidTail(account.uid)}的Cookie`);
        await new Promise<void>((resolve) => setTimeout(resolve, 1000));
        cnt++;
      }
    }
  }
  if (cnt > 0) showSnackbar.success(`成功更新${cnt}位账户的Cookie`);
}

/**
 * 更新用户 Cookie
 * @since Beta v0.14.4
 * @param data - 用户信息
 * @returns 刷新后的账号，失败时返回 false
 */
async function updateAccountCk(
  data: TGApp.App.Account.User,
): Promise<TGApp.App.Account.User | false> {
  const [{ default: passportReq }, { default: bbsReq }] = await Promise.all([
    import("@req/passportReq.js"),
    import("@req/bbsReq.js"),
  ]);
  const ck = { ...data.cookie };
  await showLoading.update("正在获取 LToken");
  try {
    const ltokenRes = await passportReq.lToken.get(ck);
    if (ltokenRes.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${ltokenRes.retcode}]${ltokenRes.message}`);
      await TGLogger.Warn(`获取LToken失败：${ltokenRes.retcode}-${ltokenRes.message}`);
      return false;
    }
    ck.ltoken_v2 = ltokenRes.data.ltoken_v2;
  } catch (e) {
    const errMsg = getErrorMessage(e);
    await showLoading.end();
    showSnackbar.error(`获取LToken失败：${errMsg}`);
    await TGLogger.Error(`获取LToken异常：${errMsg}`);
    return false;
  }
  await showLoading.update("正在获取 CookieToken");
  try {
    const cookieTokenRes = await passportReq.cookieToken(ck);
    if (cookieTokenRes.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${cookieTokenRes.retcode}]${cookieTokenRes.message}`);
      await TGLogger.Warn(
        `获取CookieToken失败：${cookieTokenRes.retcode}-${cookieTokenRes.message}`,
      );
      return false;
    }
    ck.cookie_token_v2 = cookieTokenRes.data.cookie_token_v2;
  } catch (e) {
    const errMsg = getErrorMessage(e);
    await showLoading.end();
    showSnackbar.error(`获取CookieToken失败：${errMsg}`);
    await TGLogger.Error(`获取CookieToken异常：${errMsg}`);
    return false;
  }
  await showLoading.update("正在获取用户信息");
  let briefInfo: TGApp.App.Account.BriefInfo | undefined;
  try {
    const briefRes = await bbsReq.currentUserInfo(ck);
    if (briefRes.retcode !== 0) {
      await showLoading.end();
      showSnackbar.error(`[${briefRes.retcode}]${briefRes.message}`);
      await TGLogger.Warn(`获取用户数据失败：${briefRes.retcode}-${briefRes.message}`);
      return false;
    }
    briefInfo = {
      nickname: briefRes.data.user_info.nickname,
      uid: briefRes.data.user_info.uid,
      avatar: briefRes.data.user_info.avatar_url,
      desc: briefRes.data.user_info.introduce,
    };
  } catch (e) {
    const errMsg = getErrorMessage(e);
    await showLoading.end();
    showSnackbar.error(`获取用户信息失败：${errMsg}`);
    await TGLogger.Error(`获取用户信息异常：${errMsg}`);
    return false;
  }
  if (!briefInfo) {
    await showLoading.end();
    showSnackbar.error("获取用户信息失败");
    return false;
  }
  const updated = formatDateTime(Date.now());
  await showLoading.update("正在写入数据库");
  try {
    await saveCookie(data.uid, ck, briefInfo);
    return { uid: data.uid, cookie: ck, brief: briefInfo, updated };
  } catch (innerErr) {
    console.error(innerErr);
    return false;
  }
}

/**
 * 备份用户数据
 * @since Beta v0.12.0
 * @param dir - 备份目录
 * @returns 无返回值
 */
async function backUpAccount(dir: string): Promise<void> {
  if (!(await appFs.exists(dir))) {
    await TGLogger.Warn("不存在指定的账户备份目录，即将创建");
    await appFs.mkdir(dir, { recursive: true });
  }
  const accounts = await getAllAccount();
  await appFs.writeTextFile(`${dir}${path.sep()}accounts.json`, JSON.stringify(accounts, null, 2));
  await TGLogger.Info("账户数据备份完成");
}

/**
 * 恢复用户数据
 * @since Beta v0.13.2
 * @param dir - 恢复目录
 * @returns 是否恢复成功
 */
async function restoreAccount(dir: string): Promise<boolean> {
  if (!(await appFs.exists(dir))) {
    await TGLogger.Warn("不存在指定的账户备份目录");
    return false;
  }
  try {
    const filePath = `${dir}${path.sep()}accounts.json`;
    if (!(await appFs.exists(filePath))) {
      await TGLogger.Warn("不存在指定的账户备份文件");
      return false;
    }
    const data = await appFs.readTextFile(filePath);
    const accounts: Array<TGApp.App.Account.User> = JSON.parse(data);
    for (const account of accounts) {
      await saveAccount({ ...account, cookie: normalizeAccountCookie(account.cookie) });
    }
  } catch (e) {
    await TGLogger.Error(`[UserAccount][restoreAccount] ${e}`);
    return false;
  }
  return true;
}

/**
 * 复制账号 Cookie，格式与 Cookie 登录解析保持一致。
 * @since Beta v0.13.2
 * @param cookie - cookie
 * @returns ck
 */
function copyCookie(cookie: TGApp.App.Account.Cookie): string {
  return formatAccountCookie(cookie);
}

/**
 * 获取指定用户账号
 * @since Beta v0.11.3
 * @param uid - 用户UID
 * @returns 用户账号
 */
async function getGameAccount(uid: string): Promise<Array<TGApp.Sqlite.Account.Game>> {
  const db = await TGSqlite.getDB();
  return await db.select<Array<TGApp.Sqlite.Account.Game>>(
    "SELECT * FROM GameAccount WHERE uid = $1 ORDER BY gameBiz, gameUid;",
    [uid],
  );
}

/**
 * 获取已保存账号关联的游戏 UID，仅读取指定游戏的角色标识。
 * @since Beta v0.14.2
 * @param biz - 游戏业务标识
 * @returns 去重后的游戏 UID
 */
async function getSavedGameUids(biz: string): Promise<Array<string>> {
  const db = await TGSqlite.getDB();
  const rows = await db.select<Array<{ gameUid: string }>>(
    `SELECT DISTINCT game.gameUid FROM GameAccount game
     INNER JOIN UserAccount account ON account.uid = game.uid
     WHERE game.gameBiz = $1;`,
    [biz],
  );
  return rows.map((row) => row.gameUid);
}

/**
 * 获取指定 GameUid 的 uid
 * @since Beta v0.9.6
 * @param gid - 游戏 UID
 * @param biz - 游戏 BIZ
 * @returns UID或false
 */
async function getGameAccountByGid(
  gid: string,
  biz: string = "hk4e_cn",
): Promise<TGApp.Sqlite.Account.Game | false> {
  const db = await TGSqlite.getDB();
  const res = await db.select<Array<TGApp.Sqlite.Account.Game>>(
    "SELECT * FROM GameAccount WHERE gameUid = $1 AND gameBiz = $2",
    [gid, biz],
  );
  if (res.length === 0) return false;
  return res[0];
}

/**
 * 切换到指定游戏账号
 * @since Beta v0.11.3
 * @param uid - 米社UID
 * @param gameUid - 游戏UID
 * @returns 无返回值
 */
async function switchGameAccount(uid: string, gameUid: string): Promise<void> {
  await TGSqlite.getDB();
  const updated = formatDateTime(Date.now());
  await TGSqlite.executeTransaction([
    {
      query: "UPDATE GameAccount SET isChosen = 0, updated = $1 WHERE uid = $2;",
      values: [updated, uid],
    },
    {
      query: "UPDATE GameAccount SET isChosen = 1, updated = $1 WHERE uid = $2 AND gameUid = $3;",
      values: [updated, uid, gameUid],
    },
  ]);
}

/**
 * 获取最近的游戏账户
 * @since Beta v0.7.8
 * @param uid - 米社UID
 * @returns 游戏账户
 */
async function getCurGameAccount(uid: string): Promise<TGApp.Sqlite.Account.Game | false> {
  const gameAccounts = await getGameAccount(uid);
  if (gameAccounts.length === 0) return false;
  const giAccounts = gameAccounts.filter((account) => account.gameBiz === "hk4e_cn");
  if (giAccounts.length === 0) return false;
  const curGameAccount = giAccounts.find((account) => account.isChosen === 1);
  if (!curGameAccount) return giAccounts[0];
  return curGameAccount;
}

/**
 * 保存游戏账户数据
 * @since Beta v0.11.3
 * @param uid - 米社UID
 * @param accounts - 账户数据
 * @returns 无返回值
 */
async function saveGameAccount(
  uid: string,
  accounts: Array<TGApp.BBS.Game.Account>,
): Promise<void> {
  const db = await TGSqlite.getDB();
  for (const account of accounts) {
    const isChosen = account.is_chosen ? 1 : 0;
    const isOfficial = account.is_official ? 1 : 0;
    const timeNow = formatDateTime(Date.now());
    await db.execute(
      `
          INSERT INTO GameAccount(uid, gameBiz, gameUid, isChosen, isOfficial,
                                  level, nickname, region, regionName, updated)
          VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
          ON CONFLICT(uid, gameBiz, gameUid)
              DO UPDATE
              SET isChosen   = $4,
                  isOfficial = $5,
                  level      = $6,
                  nickname   = $7,
                  region     = $8,
                  regionName = $9,
                  updated    = $10;
      `,
      [
        uid,
        account.game_biz,
        account.game_uid,
        isChosen,
        isOfficial,
        account.level,
        account.nickname,
        account.region,
        account.region_name,
        timeNow,
      ],
    );
  }
}

/**
 * 删除指定游戏账户
 * @since Beta v0.11.3
 * @param account - 游戏账户
 * @returns 无返回值
 */
async function deleteGameAccount(account: TGApp.Sqlite.Account.Game): Promise<void> {
  const db = await TGSqlite.getDB();
  await db.execute("DELETE FROM GameAccount WHERE uid = $1 AND gameUid = $2 AND gameBiz = $3;", [
    account.uid,
    account.gameUid,
    account.gameBiz,
  ]);
}

/**
 * 删除米社账号凭据及游戏账号绑定关系
 *
 * 仅删除 UserAccount 与 GameAccount，不删除以 gameUid 为键保存的战绩、角色、背包等数据。
 * @since Beta v0.11.3
 * @param uid - 米社UID
 * @returns 无返回值
 */
async function deleteAccount(uid: string): Promise<void> {
  await TGSqlite.getDB();
  await TGSqlite.executeTransaction([
    { query: "DELETE FROM GameAccount WHERE uid = $1;", values: [uid] },
    { query: "DELETE FROM UserAccount WHERE uid = $1;", values: [uid] },
  ]);
}

const TSUserAccount = {
  account: {
    getAllUid: getAllAccountId,
    getAllAccount,
    getRestorableAccount,
    getAccount: getUserAccount,
    saveAccount,
    saveCookie,
    updateCk: updateAllAccountCk,
    copy: copyCookie,
    deleteAccount,
    backup: backUpAccount,
    restore: restoreAccount,
  },
  game: {
    getAccount: getGameAccount,
    getSavedGameUids,
    getAccountByGid: getGameAccountByGid,
    switchAccount: switchGameAccount,
    getCurAccount: getCurGameAccount,
    saveAccounts: saveGameAccount,
    deleteAccount: deleteGameAccount,
  },
};

export default TSUserAccount;
