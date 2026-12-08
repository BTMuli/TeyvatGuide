/**
 * 米社数据状态管理
 * @since Beta v0.14.2
 */
import { getErrorMessage } from "@utils/network/errorMessage.js";
import TGLogger from "@utils/system/TGLogger.js";
import { defineStore } from "pinia";
import { onScopeDispose, shallowRef } from "vue";

const BBS_STORE_KEY = "bbs";
const UPVOTE_TYPE_CACHE_TTL_MS = 7 * 24 * 60 * 60 * 1000;
const UPVOTE_TYPE_RETRY_COOLDOWN_MS = 60 * 1000;
const DEFAULT_UPVOTE_TYPES: Array<TGApp.BBS.Upvote.Item> = [
  { id: 1, name: "点赞", tag_url: "", main_url: "" },
];

/**
 * 帖子点赞类型及其缓存时间。
 * @since Beta v0.14.2
 */
type PostUpvoteTypeCache = {
  savedAt: number;
  config: TGApp.BBS.Upvote.Config;
};

/**
 * 解析接口或持久缓存中的点赞类型配置。
 * @since Beta v0.14.2
 * @param value - 配置对象或 JSON 字符串
 * @returns 点赞类型配置
 */
function parsePostUpvoteTypes(value: unknown): TGApp.BBS.Upvote.Config {
  let source: unknown = value;
  if (typeof source === "string") {
    try {
      source = JSON.parse(source);
    } catch {
      return {};
    }
  }
  if (typeof source !== "object" || source === null || Array.isArray(source)) return {};
  return <TGApp.BBS.Upvote.Config>source;
}

/**
 * 解析其他窗口写入的点赞类型缓存。
 * @since Beta v0.14.2
 * @param value - 跨窗口同步的缓存对象
 * @returns 有效的缓存；缓存外壳无效时返回 undefined
 */
function readPostUpvoteTypeCache(value: unknown): PostUpvoteTypeCache | undefined {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return undefined;
  const cache = <Partial<PostUpvoteTypeCache>>value;
  if (typeof cache.savedAt !== "number" || !Number.isFinite(cache.savedAt)) return undefined;
  const config = parsePostUpvoteTypes(cache.config);
  if (Object.keys(config).length === 0) return undefined;
  return { savedAt: cache.savedAt, config };
}

const useBBSStore = defineStore(
  BBS_STORE_KEY,
  () => {
    // 游戏列表
    const gameList = shallowRef<Array<TGApp.BBS.Game.Item>>([]);
    // 游戏卡片配置项
    const gameUidCards = shallowRef<Record<string, TGApp.BBS.AppConfig.GameUidCardConf>>({});
    // 版块数据
    const forumList = shallowRef<Array<TGApp.BBS.Forum.GameForum>>([]);
    // 点赞类型与缓存时间由 Pinia 持久化；请求和冷却状态仅保留在当前 store 实例中。
    const postUpvoteTypeCache = shallowRef<PostUpvoteTypeCache>({ savedAt: 0, config: {} });
    let upvoteTypesRequest: Promise<void> | undefined;
    let lastUpvoteTypesAttemptAt = 0;

    /**
     * 获取指定游戏的点赞类型，未命中时使用默认分组。
     * @since Beta v0.14.2
     * @param gameId - 游戏 ID
     * @returns 当前游戏可用的点赞类型
     */
    function getPostUpvoteTypes(gameId?: number | string): Array<TGApp.BBS.Upvote.Item> {
      const config = postUpvoteTypeCache.value.config;
      const types = config[String(gameId ?? 0)];
      if (Array.isArray(types) && types.length > 0) return types;
      const fallbackTypes = config["0"];
      return Array.isArray(fallbackTypes) && fallbackTypes.length > 0
        ? fallbackTypes
        : DEFAULT_UPVOTE_TYPES;
    }

    /**
     * 确保点赞配置有效；过期时刷新，并发调用复用同一请求。
     * @since Beta v0.14.2
     * @returns 配置读取或刷新完成后的 Promise
     */
    function ensurePostUpvoteTypes(): Promise<void> {
      if (upvoteTypesRequest) return upvoteTypesRequest;
      const now = Date.now();
      const cache = postUpvoteTypeCache.value;
      if (Object.keys(cache.config).length > 0 && now - cache.savedAt < UPVOTE_TYPE_CACHE_TTL_MS) {
        return Promise.resolve();
      }
      if (now - lastUpvoteTypesAttemptAt < UPVOTE_TYPE_RETRY_COOLDOWN_MS) {
        return Promise.resolve();
      }
      lastUpvoteTypesAttemptAt = now;
      upvoteTypesRequest = Promise.resolve()
        .then(async () => {
          const { default: apiHubReq } = await import("@req/apiHubReq.js");
          const response = await apiHubReq.appConfig();
          if (response.retcode !== 0) {
            throw new Error(`[${response.retcode}] ${response.message}`);
          }
          const config = parsePostUpvoteTypes(response.data.config.upvote_type_list);
          if (Object.keys(config).length === 0) throw new Error("点赞类型配置为空");
          postUpvoteTypeCache.value = { savedAt: Date.now(), config };
        })
        .catch((error: unknown) => {
          void TGLogger.Warn(`[BBSStore] 获取点赞类型失败：${getErrorMessage(error)}`).catch(
            () => undefined,
          );
        })
        .finally(() => {
          upvoteTypesRequest = undefined;
        });
      return upvoteTypesRequest;
    }

    /**
     * 同步其他窗口更新的点赞配置，不覆盖当前窗口的其他米社数据。
     * @since Beta v0.14.2
     * @param event - 本地存储变更事件
     */
    function syncPostUpvoteTypes(event: StorageEvent): void {
      if (event.key !== BBS_STORE_KEY || event.newValue === null) return;
      try {
        const state: { postUpvoteTypeCache?: PostUpvoteTypeCache } = JSON.parse(event.newValue);
        const cache = readPostUpvoteTypeCache(state.postUpvoteTypeCache);
        if (!cache || cache.savedAt <= postUpvoteTypeCache.value.savedAt) return;
        postUpvoteTypeCache.value = cache;
      } catch {
        // 无效的跨窗口缓存不影响当前配置。
      }
    }

    if (typeof window !== "undefined") {
      window.addEventListener("storage", syncPostUpvoteTypes);
      onScopeDispose(() => window.removeEventListener("storage", syncPostUpvoteTypes));
    }

    // 刷新游戏列表
    async function refreshGameList(): Promise<void> {
      try {
        const { default: apiHubReq } = await import("@req/apiHubReq.js");
        const resp = await apiHubReq.game();
        if (resp.retcode !== 0) {
          await TGLogger.Warn(`[BBSStore] 获取游戏列表失败：${resp.retcode} ${resp.message}`);
          return;
        }
        gameList.value = resp.data.list;
      } catch (e) {
        await TGLogger.Error(`[BBSStore] 获取游戏列表异常：${getErrorMessage(e)}`);
      }
    }

    // 刷新版块列表
    async function refreshForumList(): Promise<void> {
      try {
        const { default: apiHubReq } = await import("@req/apiHubReq.js");
        const resp = await apiHubReq.forum();
        if (resp.retcode !== 0) {
          await TGLogger.Warn(`[BBSStore] 获取版块列表失败：${resp.retcode} ${resp.message}`);
          return;
        }
        forumList.value = resp.data.list;
      } catch (e) {
        await TGLogger.Error(`[BBSStore] 获取版块列表异常：${getErrorMessage(e)}`);
      }
    }

    // 刷新游戏卡片配置项
    async function refreshGameUidCards(): Promise<void> {
      try {
        const { default: apiHubReq } = await import("@req/apiHubReq.js");
        const resp = await apiHubReq.appConfig();
        if (resp.retcode !== 0) {
          await TGLogger.Warn(`[BBSStore] 获取游戏卡片配置失败：${resp.retcode} ${resp.message}`);
          return;
        }
        const conf = <TGApp.BBS.AppConfig.GameUidCardConfigParse>(
          JSON.parse(resp.data.config.game_uid_card_config)
        );
        gameUidCards.value = conf.game_uid_card_conf;
      } catch (e) {
        await TGLogger.Error(`[BBSStore] 获取游戏卡片配置异常：${getErrorMessage(e)}`);
      }
    }

    return {
      gameList,
      refreshGameList,
      forumList,
      refreshForumList,
      gameUidCards,
      refreshGameUidCards,
      postUpvoteTypeCache,
      getPostUpvoteTypes,
      ensurePostUpvoteTypes,
    };
  },
  { persist: true },
);

export default useBBSStore;
