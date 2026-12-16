/**
 * 胡桃云桌面授权凭据
 * @since Beta v0.14.2
 */
declare namespace TGApp.Plugins.Hutao.Account {
  /**
   * 浏览器授权和续期返回的凭据及实际权限。
   * @since Beta v0.14.2
   */
  type LoginRes = {
    AccessToken: string;
    ExpiresIn: number;
    RefreshToken: string;
    CanDelete: boolean;
  };

  /**
   * 当前通行证的个人资料。
   * @since Beta v0.14.2
   */
  type Profile = {
    /** 通行证邮箱 */
    email: string | null;
    /** 邮箱是否已验证 */
    emailVerified: boolean;
    /** 是否已绑定 GitHub */
    githubLinked: boolean;
    /** 已绑定的 GitHub 账号 */
    githubAccount: {
      /** GitHub 登录名 */
      username: string;
    } | null;
  };
}
