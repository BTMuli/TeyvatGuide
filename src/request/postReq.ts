/**
 * 帖子相关的请求
 * @since Beta v0.14.2
 */
import bbsEnum from "@enum/bbs.js";
import {
  isCollectionPostsResp,
  isPostDynamicResp,
  isPostFullResp,
  isPostShareResp,
} from "@req/respValidator.js";
import { getCookieTokenCookie } from "@utils/account/accountCookie.js";
import {
  getReplyContentFromSendNodes,
  serializeReplySendNodes,
  validateReplySendNodes,
} from "@utils/bbs/replyDocument.js";
import { assertPositiveNumber } from "@utils/common/typeGuards.js";
import { getRequestHeader, getReplyCookie } from "@utils/network/getRequestHeader.js";
import TGHttps from "@utils/network/TGHttps.js";

const bapBu: Readonly<string> = "https://bbs-api.miyoushe.com/post/wapi/";
const apihubReplyLikeUrl: Readonly<string> = "https://bbs-api.miyoushe.com/apihub/api/upvoteReply";
const Referer: Readonly<string> = "https://bbs.mihoyo.com/";

/**
 * 回复请求签名数据
 * @since Beta v0.13.0
 */
type ReplyRequestData = Record<string, string | number | boolean | Array<string>>;

/**
 * 校验回复请求中的 ID
 * @since Beta v0.13.0
 * @param value - 待校验的 ID
 * @param name - 错误信息中的字段名称
 */
function assertPositiveId(value: string, name: string): void {
  if (!/^[1-9]\d*$/.test(value)) throw new TypeError(`${name}必须为正整数`);
}

/**
 * 创建回复读取请求头
 * @since Beta v0.13.0
 * @param cookie - 包含 ltoken_v2 与 ltuid_v2 的 Cookie
 * @param params - 请求参数
 * @returns 带签名的请求头
 */
function getReplyReadHeaders(
  cookie: TGApp.App.Account.LoginCookie,
  params: ReplyRequestData,
): Record<string, string> {
  return {
    ...getRequestHeader(getReplyCookie(cookie), "GET", params, "K2", true),
    "x-rpc-client_type": "2",
  };
}

/**
 * 创建回复变更请求头
 * @since Beta v0.13.0
 * @param cookie - 包含 ltoken_v2 与 ltuid_v2 的 Cookie
 * @param body - 请求体
 * @returns 带签名的 JSON 请求头
 */
function getReplyWriteHeaders(
  cookie: TGApp.App.Account.LoginCookie,
  body: ReplyRequestData,
): Record<string, string> {
  return {
    ...getRequestHeader(getReplyCookie(cookie), "POST", body, "K2", true),
    "x-rpc-client_type": "2",
    "Content-Type": "application/json",
  };
}

/**
 * 校验回复内容
 * @since Beta v0.13.0
 * @param content - 回复内容
 */
function assertReplyContent(content: string): void {
  if (typeof content !== "string" || content.trim() === "") {
    throw new TypeError("回复内容不能为空");
  }
}

/**
 * 获取单个帖子信息
 * @since Beta v0.13.2
 * @param postId - 帖子 ID
 * @param cookie - Cookie
 * @param challenge - 极验验证参数
 * @returns 帖子信息响应数据
 */
async function getPostFull(
  postId: number | string,
  cookie?: TGApp.App.Account.LoginCookie,
  challenge?: string,
): Promise<TGApp.BBS.Post.FullResp> {
  const param = { post_id: postId, read: 1 };
  const header: Record<string, string> = {
    ...getRequestHeader(cookie ?? {}, "GET", param, "K2", true),
    "x-rpc-client_type": "2",
  };
  if (challenge) header["x-rpc-challenge"] = challenge;
  const resp = await TGHttps.get(
    `${bapBu}getPostFull`,
    {
      headers: header,
      query: param,
    },
    isPostFullResp,
  );
  return resp.data;
}

/**
 * 获取帖子动态数据
 * @since Beta v0.13.0
 * @param postIds - 帖子 ID 列表
 * @param cookie - 用户 Cookie，用于读取自身点赞状态
 * @returns 帖子动态数据响应
 * @remarks 用于批量刷新帖子统计与自身操作状态，不记录浏览历史。
 */
async function getPostDynamicData(
  postIds: Array<number | string>,
  cookie?: TGApp.App.Account.LoginCookie,
): Promise<TGApp.BBS.Post.DynamicResp> {
  if (postIds.length === 0) throw new TypeError("帖子 ID 列表不能为空");
  for (const id of postIds) assertPositiveId(String(id), "帖子 ID");
  const param = { post_ids: postIds.map(String).join(",") };
  const header: Record<string, string> = {
    ...getRequestHeader(cookie ?? {}, "GET", param, "K2", true),
    "x-rpc-client_type": "2",
  };
  const resp = await TGHttps.get(
    `${bapBu}getDynamicData`,
    {
      headers: header,
      query: param,
    },
    isPostDynamicResp,
  );
  return resp.data;
}

/**
 * 获取合集帖子
 * @since Beta v0.10.1
 * @param collectionId - 合集 ID
 * @returns 合集帖子响应数据
 */
async function getPostFullInCollection(
  collectionId: string,
): Promise<TGApp.BBS.Collection.PostsResp> {
  const resp = await TGHttps.get(
    `${bapBu}getPostFullInCollection`,
    {
      headers: { "Content-Type": "application/json", referer: Referer, cookie: "" },
      query: { collection_id: collectionId },
    },
    isCollectionPostsResp,
  );
  return resp.data;
}

/**
 * 获取帖子回复信息
 * @since Beta v0.13.0
 * @param postId - 帖子 ID
 * @param gid - 社区 ID
 * @param isHot - 是否热门
 * @param onlyMaster - 是否只看楼主
 * @param orderType - 排序类型
 * @param lastId - 最后 ID
 * @param size - 每页大小
 * @param cookie - 用户 Cookie，用于读取自身操作状态
 * @returns 回复信息响应数据
 */
async function getPostReplies(
  postId: string,
  gid: number,
  isHot: boolean = true,
  lastId?: string,
  onlyMaster: boolean = false,
  orderType?: TGApp.BBS.Reply.ReplyOrderTypeEnum,
  size: number = 20,
  cookie?: TGApp.App.Account.LoginCookie,
): Promise<TGApp.BBS.Reply.MainResp> {
  const params: TGApp.BBS.Reply.MainReplyParam = {
    post_id: postId,
    gids: gid,
    is_hot: isHot,
    size: size,
  };
  if (lastId) params.last_id = lastId;
  if (orderType) params.order_type = orderType;
  if (onlyMaster) {
    params.is_hot = false;
    params.only_master = onlyMaster;
    params.order_type = 1;
  }
  const resp = await TGHttps.get<TGApp.BBS.Reply.MainResp>(`${bapBu}getPostReplies`, {
    headers: cookie === undefined ? { referer: Referer } : getReplyReadHeaders(cookie, params),
    query: params,
  });
  return resp.data;
}

/**
 * 获取帖子子回复信息
 * @since Beta v0.13.0
 * @param floorId - 楼层 ID
 * @param gid - 社区 ID
 * @param postId - 帖子 ID
 * @param lastId - 最后 ID
 * @param size - 每页大小
 * @param cookie - 用户 Cookie，用于读取自身操作状态
 * @returns 子回复响应数据
 */
async function getSubReplies(
  floorId: number,
  gid: number,
  postId: string,
  lastId?: string,
  size: number = 20,
  cookie?: TGApp.App.Account.LoginCookie,
): Promise<TGApp.BBS.Reply.SubResp> {
  const params: TGApp.BBS.Reply.SubReplyParam = {
    floor_id: floorId,
    gids: gid,
    post_id: postId,
    size: size,
  };
  if (lastId) params.last_id = lastId;
  const resp = await TGHttps.get<TGApp.BBS.Reply.SubResp>(`${bapBu}getSubReplies`, {
    headers: cookie === undefined ? { referer: Referer } : getReplyReadHeaders(cookie, params),
    query: params,
  });
  return resp.data;
}

/**
 * 发布回复
 * @since Beta v0.13.0
 * @param input - 回复参数
 * @param cookie - 用户 Cookie
 * @returns 回复变更响应
 */
async function createReply(
  input: TGApp.BBS.Reply.CreateParams,
  cookie: TGApp.App.Account.LoginCookie,
): Promise<TGApp.BBS.Reply.MutationResp> {
  assertPositiveId(input.postId, "帖子 ID");
  assertPositiveNumber(input.gid, "社区 ID");
  if (input.replyId !== undefined) assertPositiveId(input.replyId, "回复 ID");

  let content = input.content;
  let structuredContent: string;
  if (input.structuredContent === undefined) {
    assertReplyContent(input.content);
    structuredContent = JSON.stringify([{ insert: `${input.content}\n` }]);
  } else {
    const nodes = validateReplySendNodes(input.structuredContent);
    const generatedContent = getReplyContentFromSendNodes(nodes);
    if (input.content !== generatedContent) throw new TypeError("回复内容与结构化内容不一致");
    content = generatedContent;
    structuredContent = serializeReplySendNodes(nodes);
  }

  const body: Record<string, string> = {
    post_id: input.postId,
    // 沿用米游社网页请求层自动注入的字符串 gids。
    gids: String(input.gid),
    content,
    structured_content: structuredContent,
  };
  if (input.replyId !== undefined) body.reply_id = input.replyId;
  const resp = await TGHttps.post<TGApp.BBS.Reply.MutationResp>(`${bapBu}releaseReply`, {
    headers: getReplyWriteHeaders(cookie, body),
    body,
  });
  return resp.data;
}

/**
 * 点赞或取消点赞回复
 * @since Beta v0.13.0
 * @param postId - 帖子 ID
 * @param replyId - 回复 ID
 * @param cookie - 用户 Cookie
 * @param cancel - 是否取消点赞
 * @param gid - 可选社区 ID
 * @returns 回复变更响应
 */
async function likeReply(
  postId: string,
  replyId: string,
  cookie: TGApp.App.Account.LoginCookie,
  cancel: boolean = false,
  gid?: number,
): Promise<TGApp.BBS.Reply.MutationResp> {
  assertPositiveId(postId, "帖子 ID");
  assertPositiveId(replyId, "回复 ID");
  const body: ReplyRequestData = { is_cancel: cancel, post_id: postId, reply_id: replyId };
  if (gid !== undefined) {
    assertPositiveNumber(gid, "社区 ID");
    body.gids = String(gid);
  }
  const resp = await TGHttps.post<TGApp.BBS.Reply.MutationResp>(apihubReplyLikeUrl, {
    headers: getReplyWriteHeaders(cookie, body),
    body,
  });
  return resp.data;
}

/**
 * 删除回复
 * @since Beta v0.13.0
 * @param postId - 帖子 ID
 * @param replyId - 回复 ID
 * @param cookie - 用户 Cookie
 * @param gid - 可选社区 ID
 * @returns 回复变更响应
 */
async function deleteReply(
  postId: string,
  replyId: string,
  cookie: TGApp.App.Account.LoginCookie,
  gid?: number,
): Promise<TGApp.BBS.Reply.MutationResp> {
  assertPositiveId(postId, "帖子 ID");
  assertPositiveId(replyId, "回复 ID");
  const body: ReplyRequestData = { post_id: postId, reply_id: replyId };
  if (gid !== undefined) {
    assertPositiveNumber(gid, "社区 ID");
    body.gids = String(gid);
  }
  const resp = await TGHttps.post<TGApp.BBS.Reply.MutationResp>(`${bapBu}deleteReply`, {
    headers: getReplyWriteHeaders(cookie, body),
    body,
  });
  return resp.data;
}

/**
 * 置顶或取消置顶帖子回复
 * @since Beta v0.13.0
 * @param postId - 帖子 ID
 * @param replyId - 回复 ID
 * @param cookie - 用户 Cookie
 * @param cancel - 是否取消置顶
 * @param gid - 可选社区 ID
 * @returns 回复变更响应
 */
async function pinReply(
  postId: string,
  replyId: string,
  cookie: TGApp.App.Account.LoginCookie,
  cancel: boolean = false,
  gid?: number,
): Promise<TGApp.BBS.Reply.MutationResp> {
  assertPositiveId(postId, "帖子 ID");
  assertPositiveId(replyId, "回复 ID");
  const body: ReplyRequestData = { is_cancel: cancel, post_id: postId, reply_id: replyId };
  if (gid !== undefined) {
    assertPositiveNumber(gid, "社区 ID");
    body.gids = String(gid);
  }
  const resp = await TGHttps.post<TGApp.BBS.Reply.MutationResp>(`${bapBu}pin/post/reply`, {
    headers: getReplyWriteHeaders(cookie, body),
    body,
  });
  return resp.data;
}

/**
 * 获取特定话题帖子列表
 * @since Beta v0.10.1
 * @param gid - 游戏分区 ID
 * @param topicId - 话题 ID
 * @param orderType - 排序方式
 * @param lastId - 最后一条帖子 ID
 * @param size - 每页大小
 * @returns 话题帖子列表响应数据
 */
async function getTopicPostList(
  gid: number,
  topicId: string,
  orderType: TGApp.BBS.Post.PostTopicSortTypeEnum = bbsEnum.post.topicSortType.LATEST,
  lastId?: string,
  size: number = 20,
): Promise<TGApp.BBS.Topic.PostResp> {
  const resp = await TGHttps.get<TGApp.BBS.Topic.PostResp>(`${bapBu}getTopicPostList`, {
    headers: { referer: Referer },
    query: {
      gids: gid,
      game_id: gid,
      topic_id: topicId,
      list_type: orderType,
      last_id: lastId ?? "",
      page_size: size,
    },
  });
  return resp.data;
}

/**
 * 获取用户发布帖子
 * @since Beta v0.10.1
 * @param uid - 用户 ID
 * @param gid - 社区 ID
 * @param offset - 偏移量
 * @returns 用户帖子响应数据
 */
async function getUserPost(
  uid: string,
  gid: number,
  offset?: string,
): Promise<TGApp.BBS.Post.UserPostResp> {
  const params: Record<string, string | number> = offset
    ? { uid, gids: gid, offset, size: 20 }
    : { uid, gids: gid, size: 20 };
  const resp = await TGHttps.get<TGApp.BBS.Post.UserPostResp>(`${bapBu}userPost`, {
    headers: { referer: Referer },
    query: params,
  });
  return resp.data;
}

/**
 * 搜索帖子
 * @since Beta v0.10.1
 * @param gid - 游戏分区 ID
 * @param keyword - 关键词
 * @param lastId - 最后一条帖子 ID
 * @param orderType - 排序方式 1-最热，2-最新
 * @returns 搜索帖子响应数据
 */
async function searchPosts(
  gid: string = "2",
  keyword: string,
  lastId: string,
  orderType: TGApp.BBS.Post.SearchSortTypeEnum,
): Promise<TGApp.BBS.Post.SearchResp> {
  const resp = await TGHttps.get<TGApp.BBS.Post.SearchResp>(`${bapBu}searchPosts`, {
    headers: { "Content-Type": "application/json" },
    query: { gids: gid, keyword, last_id: lastId, size: 20, order_type: orderType },
  });
  return resp.data;
}

/**
 * 获取用户收藏帖子
 * @since Beta v0.13.2
 * @param cookie - 用户 cookie
 * @param uid - 用户 UID
 * @param offset - 偏移量
 * @returns 用户收藏帖子响应数据
 */
async function userFavouritePost(
  cookie: TGApp.App.Account.Cookie,
  uid: string,
  offset: string = "",
): Promise<TGApp.BBS.Collection.UserPostResp> {
  const ck = getCookieTokenCookie(cookie);
  const params = { size: "20", uid, offset };
  const resp = await TGHttps.get<TGApp.BBS.Collection.UserPostResp>(`${bapBu}userFavouritePost`, {
    headers: getRequestHeader(ck, "GET", params),
    query: params,
  });
  return resp.data;
}

/**
 * 上报一次帖子转发。
 * @since Beta v0.14.2
 * @param postId - 帖子 ID
 * @param cookie - 可用的 App 会话 Cookie；游客不传
 * @returns 上报接口的业务响应
 * @remarks APK IShareService.sharePost 的请求体仅包含 post_id。
 */
async function sharePost(
  postId: string,
  cookie?: TGApp.App.Account.SignCookie,
): Promise<Pick<TGApp.BBS.Response.Base, "retcode" | "message">> {
  assertPositiveId(postId, "post_id");
  const body = { post_id: postId };
  const resp = await TGHttps.post(
    "https://bbs-api.miyoushe.com/post/api/sharePost",
    {
      body,
      headers: {
        ...getRequestHeader(cookie ?? {}, "POST", body, "K2", true),
        "Content-Type": "application/json",
        "x-rpc-client_type": "2",
      },
      timeout: 10000,
    },
    isPostShareResp,
  );
  return resp.data;
}

const postReq = {
  collection: getPostFullInCollection,
  dynamic: getPostDynamicData,
  post: getPostFull,
  share: sharePost,
  topic: getTopicPostList,
  reply: {
    main: getPostReplies,
    sub: getSubReplies,
    create: createReply,
    like: likeReply,
    delete: deleteReply,
    pin: pinReply,
  },
  search: searchPosts,
  user: { post: getUserPost, favorite: userFavouritePost },
};

export default postReq;
