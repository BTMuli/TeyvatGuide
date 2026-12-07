/**
 * 米游社帖子点赞类型。
 * @since Beta v0.14.2
 */

declare namespace TGApp.BBS.Upvote {
  /**
   * 点赞类型 ID。
   * @since Beta v0.14.2
   */
  type TypeId = string | number;

  /**
   * 单个点赞类型及其展示资源。
   * @since Beta v0.14.2
   */
  type Item = {
    /** 点赞类型 ID */
    id: TypeId;
    /** 点赞类型名称 */
    name: string;
    /** 常态图标 URL */
    tag_url: string;
    /** 点赞动画或主展示资源 URL */
    main_url: string;
  };

  /**
   * 按游戏 ID 分组的点赞类型配置。
   * @since Beta v0.14.2
   */
  type Config = Record<string, Array<Item>>;

  /**
   * 帖子点赞响应数据。
   * @since Beta v0.14.2
   */
  type Response = TGApp.BBS.Response.BaseWithData<{
    /** 当前点赞类型 ID */
    current_upvote_type: TypeId;
  }>;

  /**
   * 点赞状态变化。
   * @since Beta v0.14.2
   */
  type Change = {
    /** 当前点赞类型 ID */
    upvoteType: TypeId;
    /** 当前点赞数量 */
    count: number;
    /** 各点赞类型的最新数量，未查询统计时不提供 */
    upvoteStats?: Array<TGApp.BBS.Post.StatUpvote>;
  };
}
