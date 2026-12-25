/**
 * 米社应用配置类型
 * @since Beta v0.14.4
 */

declare namespace TGApp.BBS.AppConfig {
  /**
   * 应用配置返回响应
   * @since Beta v0.8.2
   */
  type Resp = TGApp.BBS.Response.BaseWithData<FullRes>;

  /**
   * 应用配置返回
   * @since Beta v0.8.2
   */
  type FullRes = {
    /** 应用配置 */
    config: FullData;
  };

  /**
   * 应用配置
   * @since Beta v0.14.2
   */
  type FullData = {
    /**
     * 游戏 UID 卡片配置
     * @remarks 序列化，反序列化后是 {@link GameUidCardConfigParse}
     */
    game_uid_card_config: string;
    /**
     * 帖子点赞类型配置
     * @remarks 序列化，反序列化后是 {@link TGApp.BBS.Upvote.Config}
     */
    upvote_type_list: string;
  };

  /**
   * 游戏 UID 卡片配置
   * @since Beta v0.8.2
   */
  type GameUidCardConfigParse = {
    /**
     * 游戏 UID 卡片配置项
     * @remarks 键为游戏 ID
     */
    game_uid_card_conf: Record<string, GameUidCardConf>;
  };

  /**
   * 游戏 UID 卡片配置
   * @since Beta v0.14.4
   */
  type GameUidCardConf = {
    /** 主文本颜色 */
    main_text_color: string;
    /** 是否开启 */
    is_open: boolean;
    /** 背景色 */
    background_color: string;
    /** 图片 URL */
    image_url: string;
    /** APK 深浅主题配色，八位颜色使用 Android 的 AARRGGBB 顺序 */
    theme_v2?: {
      light?: GameUidCardThemeConf | null;
      dark?: GameUidCardThemeConf | null;
    } | null;
  };

  /**
   * 游戏 UID 卡片的 APK 主题配色
   * @since Beta v0.14.4
   */
  type GameUidCardThemeConf = {
    /** 卡片底色 */
    card_background_color?: string | null;
    /** UID 与复制按钮颜色 */
    uid_number_color?: string | null;
    /** 昵称、服务器与等级颜色 */
    role_info_text_color?: string | null;
    /** 游戏标签文字颜色 */
    game_tag_text_color?: string | null;
    /** 游戏标签描边颜色 */
    game_tag_stroke_color?: string | null;
  };
}
