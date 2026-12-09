/**
 * 米社版块类型
 * @since Beta v0.14.2
 */

declare namespace TGApp.BBS.Forum {
  /**
   * 获取所有版块信息返回响应
   * @since Beta v0.10.1
   */
  type GameForumResp = TGApp.BBS.Response.BaseWithData<GameForumRes>;

  /**
   * 获取所有版块信息返回数据
   * @since Beta v0.10.1
   */
  type GameForumRes = {
    /** 所有版块信息 */
    list: Array<GameForum>;
  };

  /**
   * 获取版块帖子列表请求参数
   * @since Beta v0.10.0
   */
  type PostForumParams = {
    /** 版块ID */
    forum_id: number;
    /** 分区ID */
    gids: number;
    /**
     * 排序类型
     * @remarks 仅用于获取最近帖子
     */
    sort_type?: TGApp.BBS.Post.ForumSortTypeEnum;
    /** 页面尺寸 */
    page_size: number;
    /** 是否精华 */
    is_good: boolean;
    /** 偏移ID */
    last_id?: string;
  };

  /**
   * 获取版块帖子列表返回
   * @since Beta v0.7.1
   */
  type PostForumResp = TGApp.BBS.Response.BaseWithData<PostForumRes>;

  /**
   * APK 发现推荐流响应
   * @since Beta v0.13.0
   */
  type DiscoverResp = TGApp.BBS.Response.BaseWithData<DiscoverRes>;

  /**
   * APK 发现推荐流数据
   * @since Beta v0.13.0
   */
  type DiscoverRes = Pick<PostForumRes, "list" | "last_id"> & {
    /** 是否最后一页；原生推荐流可能省略此字段 */
    is_last?: boolean;
  };

  /**
   * 分区内配置了图区榜单的版块。
   * @since Beta v0.13.2
   */
  type ImageRankForum = {
    /** 版块 ID */
    forum_id: number;
    /** 榜单名称 */
    post_image_list_name: string;
    /** 版块开放的榜单类型 */
    typeList: Array<number>;
  };

  /**
   * 分区的图区榜单目录响应。
   * @since Beta v0.13.2
   */
  type ImageRankForumsResp = TGApp.BBS.Response.BaseWithData<{ list: Array<ImageRankForum> }>;

  /**
   * 图区榜单卡片的图片信息。
   * @since Beta v0.13.2
   */
  type ImageRankCover = Pick<TGApp.BBS.Post.Image, "url" | "width" | "height">;

  /**
   * 图区榜单卡片数据。
   * @since Beta v0.14.2
   */
  type ImageRankPost = {
    /** 帖子标题、ID、发帖时间与备用封面 */
    post: Pick<
      TGApp.BBS.Post.Post,
      "post_id" | "subject" | "cover" | "images" | "created_at" | "updated_at"
    >;
    /** 带尺寸的榜单封面 */
    cover: ImageRankCover | null;
    /** 帖子图片，可在缺少封面时使用 */
    image_list: Array<ImageRankCover>;
    /** 当前账号的点赞状态；匿名响应可能为空或省略 */
    self_operation?: Pick<TGApp.BBS.User.SelfOperation, "upvote_type"> | null;
    /** 作者资料 */
    user:
      | (Pick<TGApp.BBS.Post.User, "uid" | "nickname" | "avatar_url" | "pendant" | "introduce"> & {
          avatar_ext?: TGApp.BBS.User.AvatarExt | null;
          certification?: Pick<TGApp.BBS.User.Certification, "label"> | null;
          level_exp?: Pick<TGApp.BBS.User.LevelExp, "level"> | null;
        })
      | null;
    /** 帖子互动统计 */
    stat:
      | (Pick<
          TGApp.BBS.Post.Stat,
          "view_num" | "like_num" | "reply_num" | "bookmark_num" | "forward_num"
        > & {
          /** 各点赞类型的数量；响应可能省略该字段 */
          post_upvote_stat?: Array<TGApp.BBS.Post.StatUpvote>;
        })
      | null;
  };

  /**
   * 图区榜单帖子列表响应。
   * @since Beta v0.13.2
   */
  type ImageRankPostsResp = TGApp.BBS.Response.BaseWithData<{
    /** 帖子按榜单顺序返回 */
    list: Array<ImageRankPost>;
    /** 是否最后一页 */
    is_last: boolean;
    /** 下一页游标 */
    last_id: string | number;
  }>;

  /**
   * 分区版块信息
   * @since Beta v0.6.8
   */
  type GameForum = {
    /** 游戏 ID */
    game_id: number;
    /** 版块信息 */
    forums: Array<GameForumItem>;
  };

  /**
   * 版块信息
   * @since Beta v0.13.0
   */
  type GameForumItem = {
    /** 版块 ID */
    id: number;
    /** 游戏 ID */
    game_id: number;
    /** 版块名称 */
    name: string;
    /** 排序 */
    order: number;
    /** 父版块 ID */
    f_id: number;
    /** 是否可见（1 可见，0 不可见） */
    visible: number;
    /** 创建类型 */
    create_type: number;
    /** 版块支持的帖子类型，旧缓存可能缺失 */
    view_type?: number;
    /** 发帖限制 */
    post_limit: number;
    /** 最大置顶数 */
    max_top: number;
    /** 发帖排序（如 reply 表示按最新回复） */
    post_order: string;
    /** 来源类型 */
    src_type: number;
    /** 图标 */
    icon: string;
    /** 头图 */
    header_image: string;
    /** 热度 */
    hot_score: number;
    /** 纯图标 */
    icon_pure: string;
    /** 描述 */
    des: string;
    /** 帖子数 */
    post_num: number;
    /** 今日帖子数 */
    today_post: number;
    /** 回复类型 */
    reply_type: number;
    /** 编辑帖子权限 */
    edit_post: number;
    /** 创建时间（格式：yyyy-MM-dd HH:mm:ss） */
    created_at: string;
    /** 更新时间（格式：yyyy-MM-dd HH:mm:ss） */
    updated_at: string;
    /** 显示类型 */
    show_type: number;
    /** 默认标签 */
    default_tab: number;
    /** 说明 */
    read_me: string;
    /** 分类列表 */
    forum_cate_list: Array<ForumCate>;
    /** 视频分类列表 */
    video_cat_list: Array<ForumCate>;
  };

  /**
   * 视频分类
   * @since Beta v0.8.4
   */
  type ForumCate = {
    /** 分类 ID */
    id: number;
    /** 分类名称 */
    name: string;
    /** 版块 ID */
    forum_id: number;
    /** 描述 */
    desc?: string;
    /** 备注 */
    remark?: string;
  };

  /**
   * 版块帖子列表
   * @since Beta v0.7.2
   */
  type PostForumRes = {
    /** 最后一条帖子 ID */
    last_id: string;
    /** 是否最后一页 */
    is_last: boolean;
    /** 是否原创 */
    is_origin: boolean;
    /** 当前页码 */
    page: number;
    /** 数据盒子 */
    databox: unknown;
    /** 帖子列表 */
    list: Array<TGApp.BBS.Post.FullData>;
  };

  /**
   * 获取版块主页信息返回响应
   * @since Beta v0.13.0
   */
  type MainResp = TGApp.BBS.Response.BaseWithData<MainRes>;

  /**
   * 获取版块主页信息返回数据
   * @since Beta v0.13.0
   */
  type MainRes = GameForumItem & {
    /** 置顶帖子列表 */
    top_posts: Array<TopPost> | null;
  };

  /**
   * 版块置顶帖子
   * @since Beta v0.13.0
   */
  type TopPost = {
    /** 帖子 ID */
    post_id: string;
    /** 游戏 ID */
    game_id: number;
    /** 所属版块 ID */
    f_forum_id: number;
    /** 帖子标题 */
    subject: string;
    /** 帖子封面 */
    cover: string;
    /** 浏览类型 */
    view_type: number;
    /** 回复时间 */
    reply_time: string;
    /** 创建时间 */
    created_at: string;
  };
}
