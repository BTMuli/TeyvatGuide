/**
 * 应用状态管理
 * @since Beta v0.14.2
 */

import bbsEnum from "@enum/bbs.js";
import gameEnum from "@enum/game.js";
import { event, path } from "@tauri-apps/api";
import { postLayout } from "@utils/bbs/postLayout.js";
import type { PostLayout } from "@utils/bbs/postLayout.js";
import { getInitDeviceInfo } from "@utils/common/toolFunc.js";
import { defineStore } from "pinia";
import { computed, ref } from "vue";

const useAppStore = defineStore(
  "app",
  () => {
    /** 应用打包时间 */
    const buildTime = ref<string>("");
    /** 启动时自动更新数据库 */
    const autoUpdateDatabase = ref<boolean>(false);
    /** 侧边栏设置 */
    const sidebar = ref({ collapse: true });
    /** 开发者模式 */
    const devMode = ref<boolean>(false);
    /** 应用主题 */
    const theme = ref<string>("default");
    /** 是否登录 */
    const isLogin = ref<boolean>(false);
    /** 用户数据目录 */
    const userDir = ref<string>("");
    /** 数据库路径 */
    const dbPath = ref<Readonly<string>>("");
    /** 日志目录 */
    const logDir = ref<string>("");
    /** 游戏安装目录 */
    const gameDir = ref<string>("未设置");
    /** 设备信息 */
    const deviceInfo = ref<TGApp.App.Device.DeviceInfo>(getInitDeviceInfo());
    /** 服务器 */
    const server = ref<TGApp.Game.Base.ServerTypeEnum>(gameEnum.server.CN_QD01);
    /** 语言 */
    const lang = ref<TGApp.Game.Anno.AnnoLangEnum>(gameEnum.anno.lang.CHS);
    /** 最近的资讯类型 */
    const recentNewsType = ref<TGApp.BBS.Post.NewsTypeEnum>(bbsEnum.post.newsType.NOTICE);
    /** 是否开启分辨率回正 */
    const needResize = ref<string>("true");
    /**
     * 分享图生成默认设置
     * @example
     * 0 - 默认保存到文件
     * 10 - 当大小超过10MB时保存到文件，否则保存到剪贴板
     */
    const shareDefaultFile = ref<number>(10);
    /** 图像压缩质量 */
    const imageQualityPercent = ref<number>(80);
    /**
     * 启动时自动清理 WebView 磁盘缓存的阈值，单位为 MiB；设为 0 禁用自动清理。
     * @since Beta v0.14.2
     */
    const cacheCleanupThresholdMib = ref<number>(128);
    /** 无痕浏览 */
    const incognito = ref<boolean>(true);
    /** 隐藏 UID */
    const hideUid = ref<boolean>(false);
    /** 帖子宽窄视图 */
    const postViewWide = ref<boolean>(true);
    /** 帖子列表布局 */
    const postLayoutMode = ref<PostLayout>(postLayout.GRID);
    /** 兼容仅支持网格/列表的帖子页面 */
    const postGridMode = computed<boolean>({
      get: () => postLayoutMode.value !== postLayout.LIST,
      set: (value) => {
        postLayoutMode.value = value ? postLayout.GRID : postLayout.LIST;
      },
    });
    /** 祈愿记录网格/列表视图 */
    const gachaGridMode = ref<boolean>(false);
    /** 是否取消点赞 */
    const cancelLike = ref<boolean>(true);
    /** 关闭窗口时最小化到托盘 */
    const closeToTray = ref<boolean>(false);
    /** 展示反馈按钮 */
    const showFeedback = ref<boolean>(true);
    /** 上次展示更新说明的应用版本 */
    const lastChangelogVersion = ref<string>("");
    /** 是否跟随系统代理；关闭时所有请求直连 */
    const useProxy = ref<boolean>(false);
    /**
     * 上次检测更新时间
     * @remarks LastUpdateCheckTimeStamp
     */
    const lastUcts = ref<number>(0);
    let pathInitialization: Promise<void> | null = null;

    /**
     * 在应用挂载后并行读取系统路径，避免模块加载阶段阻塞首屏。
     * @since Beta v0.12.0
     * @returns 路径初始化完成
     */
    async function initializePaths(): Promise<void> {
      if (pathInitialization !== null) return await pathInitialization;
      pathInitialization = (async () => {
        const [appLocalDataDir, appConfigDir, appLogDir] = await Promise.all([
          path.appLocalDataDir(),
          path.appConfigDir(),
          path.appLogDir(),
        ]);
        if (userDir.value === "") userDir.value = `${appLocalDataDir}${path.sep()}userData`;
        if (dbPath.value === "") dbPath.value = `${appConfigDir}${path.sep()}TeyvatGuide.db`;
        if (logDir.value === "") logDir.value = appLogDir;
      })();
      try {
        await pathInitialization;
      } catch (error) {
        pathInitialization = null;
        throw error;
      }
    }

    /**
     * 初始化应用状态
     * @since Beta v0.14.2
     * @remarks 用于首次运行或重置应用状态
     * @returns 无返回值
     */
    function init(): void {
      autoUpdateDatabase.value = false;
      devMode.value = false;
      theme.value = "default";
      isLogin.value = false;
      sidebar.value.collapse = true;
      server.value = "cn_gf01";
      lang.value = "zh-cn";
      recentNewsType.value = bbsEnum.post.newsType.NOTICE;
      needResize.value = "true";
      gameDir.value = "未设置";
      shareDefaultFile.value = 10;
      imageQualityPercent.value = 10;
      cacheCleanupThresholdMib.value = 128;
      incognito.value = true;
      hideUid.value = false;
      postViewWide.value = true;
      postLayoutMode.value = postLayout.GRID;
      gachaGridMode.value = false;
      cancelLike.value = true;
      closeToTray.value = false;
      showFeedback.value = true;
      lastChangelogVersion.value = "";
      useProxy.value = false;
      lastUcts.value = 0;
      initDevice();
    }

    /**
     * 设置隐藏 UID 状态（供跨窗口同步使用）
     * @since Beta v0.13.0
     * @param value - 是否隐藏 UID
     * @returns 无返回值
     */
    function setHideUid(value: boolean): void {
      hideUid.value = value;
    }

    /**
     * 切换当前窗口主题并通知其他窗口
     * @since Beta v0.14.2
     * @returns 主题事件发送完成
     */
    async function changeTheme(): Promise<void> {
      theme.value = theme.value === "default" ? "dark" : "default";
      await event.emit("readTheme", theme.value);
    }

    /**
     * 初始化设备信息
     * @since Beta v0.9.1
     * @returns 无返回值
     */
    function initDevice(): void {
      deviceInfo.value = getInitDeviceInfo();
    }

    /**
     * 获取图片压缩后的URL
     * @since Beta v0.9.1
     * @param url - 图片原始URL
     * @param fmt - 图片格式，可选参数
     * @returns 压缩后的图片URL
     */
    function getImageUrl(url: string, fmt?: string): string {
      let check = true;
      if (fmt && !["jpg", "png", "webp", "gif", "jpeg"].includes(fmt.toLowerCase())) check = false;
      if (url.endsWith(".gif") || (check && imageQualityPercent.value === 100)) return url;
      return `${url}?x-oss-process=image/format,png/quality,Q_${imageQualityPercent.value}`;
    }

    return {
      theme,
      buildTime,
      autoUpdateDatabase,
      sidebar,
      devMode,
      deviceInfo,
      isLogin,
      userDir,
      dbPath,
      logDir,
      server,
      lang,
      recentNewsType,
      needResize,
      gameDir,
      shareDefaultFile,
      imageQualityPercent,
      cacheCleanupThresholdMib,
      incognito,
      hideUid,
      postViewWide,
      postLayoutMode,
      postGridMode,
      gachaGridMode,
      cancelLike,
      closeToTray,
      showFeedback,
      lastChangelogVersion,
      useProxy,
      lastUcts,
      initializePaths,
      init,
      changeTheme,
      setHideUid,
      getImageUrl,
    };
  },
  {
    persist: [
      {
        key: "appPath",
        storage: window.localStorage,
        pick: ["userDir", "dbPath", "logDir", "gameDir"],
      },
      {
        key: "app",
        storage: window.localStorage,
        pick: [
          "devMode",
          "loading",
          "buildTime",
          "autoUpdateDatabase",
          "isLogin",
          "needResize",
          "shareDefaultFile",
          "imageQualityPercent",
          "cacheCleanupThresholdMib",
          "incognito",
          "hideUid",
          "sidebar",
          "postViewWide",
          "postLayoutMode",
          "gachaGridMode",
          "cancelLike",
          "closeToTray",
          "showFeedback",
          "lastChangelogVersion",
          "useProxy",
          "lastUcts",
        ],
      },
      {
        key: "theme",
        storage: window.localStorage,
        pick: ["theme", "server", "lang", "recentNewsType"],
      },
      {
        key: "deviceInfo",
        storage: window.localStorage,
        pick: ["deviceInfo"],
      },
    ],
  },
);

export default useAppStore;
