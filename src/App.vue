<!--主界面 -->
<template>
  <v-app v-model:theme="vuetifyTheme">
    <TSidebar v-if="isMain && accountReady" />
    <v-main class="app-main">
      <v-container :fluid="true" class="app-container">
        <div class="app-page-content">
          <router-view #default="{ Component, route }">
            <Transition mode="out-in" name="app-route">
              <div
                v-if="Component && accountReady"
                :key="getRouteViewKey(route)"
                class="app-route-view"
              >
                <component :is="Component" />
              </div>
              <div v-else key="app-route-loading" class="app-route-loading" role="status">
                <v-progress-circular indeterminate />
                <span>正在加载页面…</span>
              </div>
            </Transition>
          </router-view>
        </div>
        <TBackTop />
      </v-container>
    </v-main>
    <TAppChangelog
      v-if="changelogMounted"
      v-model="showChangelog"
      @after-leave="changelogMounted = false"
    />
  </v-app>
</template>
<script lang="ts" setup>
import TSidebar from "@comp/app/t-sidebar.vue";
import showDialog from "@comp/func/dialog.js";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import gameEnum from "@enum/game.js";
import { useAccountSync } from "@hooks/useAccountSync.js";
import { useTauriListeners } from "@hooks/useTauriListeners.js";
import { useWindowResize } from "@hooks/useWindowResize.js";
import type { FeedbackInternalOptions } from "@sentry/core";
import TGSqlite from "@Sql/index.js";
import useAppStore from "@store/app.js";
import useUserStore from "@store/user.js";
import { app, core, event } from "@tauri-apps/api";
import type { Event } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type CliMatches, getMatches } from "@tauri-apps/plugin-cli";
import { compareAppVersions } from "@utils/app/TGChangelog.js";
import { isCommunityProfileRoute } from "@utils/community/profileRoute.js";
import { maskUid } from "@utils/display/TGUid.js";
import TGLogger from "@utils/system/TGLogger.js";
import {
  addSentryFeedbackIntegration,
  logSentryInfo,
  reportSentryUser,
} from "@utils/system/TGSentry.js";
import { storeToRefs } from "pinia";
import { computed, defineAsyncComponent, nextTick, onMounted, ref, watch } from "vue";
import { type RouteLocationNormalizedLoaded, useRouter } from "vue-router";
import { useTheme } from "vuetify";

const TBackTop = defineAsyncComponent(() => import("@comp/app/t-back-top.vue"));
const TAppChangelog = defineAsyncComponent(() => import("@comp/app/t-app-changelog.vue"));

const keepRouteInstanceNames: ReadonlySet<string> = new Set([
  "酒馆",
  "话题",
  "版块榜单",
  "资讯",
  "新建帖子",
  "编辑帖子",
  "实用脚本",
  "角色图鉴",
  "武器图鉴",
  "圣遗物图鉴",
]);

/**
 * 计算路由内容容器的稳定键，避免目录/资料子栏目切换时整页重建。
 * @since Beta v0.14.4
 */
function getRouteViewKey(currentRoute: RouteLocationNormalizedLoaded): string {
  if (currentRoute.name === "帖子详情" || currentRoute.name === "帖子详情（JSON）") {
    return `post:${currentRoute.fullPath}:${uid.value ?? "guest"}`;
  }
  if (isCommunityProfileRoute(currentRoute)) {
    const profileUid = currentRoute.params.uid;
    const suffix = typeof profileUid === "string" && profileUid.trim() !== "" ? profileUid : "self";
    return `community-profile:${suffix}`;
  }
  const routeName = currentRoute.name?.toString();
  if (routeName !== undefined && keepRouteInstanceNames.has(routeName)) {
    return `route:${routeName}`;
  }
  return `path:${currentRoute.fullPath}`;
}

const router = useRouter();
const appStore = useAppStore();
const {
  theme,
  needResize,
  deviceInfo,
  userDir,
  gameDir,
  buildTime,
  autoUpdateDatabase,
  cacheCleanupThresholdMib,
  closeToTray,
  showFeedback,
  useProxy,
  lastChangelogVersion,
} = storeToRefs(appStore);
const userStore = useUserStore();
const { uid, account, cookie, hasGameAccount } = storeToRefs(userStore);

const win = getCurrentWindow();
const isMain = ref<boolean>(win.label === "TeyvatGuide");
const accountReady = ref<boolean>(!isMain.value);
useAccountSync(isMain.value, accountReady);
const track = useTauriListeners();
const showAndWatchWindow = useWindowResize(isMain, needResize);

/**
 * 托盘复用的米游社页面入口。
 * @since Beta v0.14.2
 */
type TrayClientAction = "daily_note" | "game_record";

const changelogMounted = ref<boolean>(false);
const showChangelog = ref<boolean>(false);
const vuetifyTheme = computed<string>(() => (theme.value === "dark" ? "dark" : "light"));
const vuetifyThemeApi = useTheme();
let databaseAppVersion: string | undefined;

watch(
  vuetifyTheme,
  (value) => {
    document.documentElement.className = theme.value;
    void vuetifyThemeApi.change(value);
  },
  { immediate: true },
);

let yaeFlag: Array<string> = [];

// 子窗口可能持有旧的账号快照，只有主窗口负责记录最后一次选择。
let savedUid = uid.value;
let pendingSave = Promise.resolve();
watch([accountReady, uid], ([ready, currentUid]) => {
  if (!isMain.value || !ready || currentUid === savedUid) return;
  savedUid = currentUid;
  pendingSave = pendingSave
    .then(async () => {
      if (currentUid) await TGSqlite.saveAppData("currentUserUid", currentUid);
      else await TGSqlite.deleteAppData("currentUserUid");
    })
    .catch(() => TGLogger.Warn("[App] 保存当前米社账号选择失败"));
});

// 米游社网页窗口持有打开时注入的 Cookie，切换身份后关闭旧页面。
watch([accountReady, uid], async ([ready, currentUid], [wasReady, previousUid]) => {
  if (!isMain.value || !ready || !wasReady || currentUid === previousUid) return;
  try {
    await core.invoke("destroy_window", { label: "mhy_client" });
  } catch (error) {
    await TGLogger.Warn(`[App] 关闭旧账号的米游社窗口失败：${error}`);
  }
});

watch([accountReady, hasGameAccount], async ([ready, hasRole]) => {
  if (!isMain.value || !ready) return;
  try {
    await core.invoke("sync_tray_login", {
      isLoggedIn: hasRole,
    });
  } catch (error) {
    await TGLogger.Warn(`[App][tray] 同步登录状态失败：${error}`);
  }
});

onMounted(async () => {
  if (isMain.value) await restoreStartupAccount();
  await track(
    event.listen("readTheme", ({ payload }: Event<string>) => {
      theme.value = payload === "default" ? "default" : "dark";
    }),
  );
  try {
    await appStore.initializePaths();
  } catch (error) {
    showSnackbar.error(`读取应用目录失败：${error}`);
  }
  if (isMain.value) {
    await core.invoke("game_http_proxy_configure", { useSystemProxy: useProxy.value });
    const title = "Teyvat Guide v" + (await app.getVersion()) + " Beta";
    await win.setTitle(title);
    console.info("[App][listenOnInit] 监听初始化事件！");
    await track(event.listen<void>("initApp", handleAppInit));
    await track(event.listen<string>("active_deep_link", handleDpListen));
    await track(event.listen<TGApp.Plugins.Yae.RsEvent>("yae_read", handleYaeListen));
    await track(event.listen("main-window-close-requested", handleWindowClose));
    await track(event.listen("tray://launch-game", handleTrayLaunch));
    await track(event.listen<TrayClientAction>("tray://open-client", handleTrayClient));
    await nextTick();
    await core.invoke("init_app", { cacheCleanupThresholdMib: cacheCleanupThresholdMib.value });
  }
  await showAndWatchWindow(win);
  if (showFeedback.value) {
    void addSentryFeedbackIntegration(getSentryFeedbackOptions());
  }
});

async function revealMainWindow(): Promise<void> {
  const window = getCurrentWindow();
  if (await window.isMinimized()) await window.unminimize();
  if (!(await window.isVisible())) await window.show();
  await window.setFocus();
}

async function handleTrayLaunch(): Promise<void> {
  let installations: Array<TGApp.Game.Installation.Item>;
  try {
    const { listGameInstallations } = await import("@utils/game/TGGameLauncher.js");
    installations = await listGameInstallations();
  } catch (error) {
    showSnackbar.error(`读取游戏安装失败：${error}`);
    await revealMainWindow();
    return;
  }
  const installation = installations.find((item) => item.isChosen) ?? installations[0];
  if (installation === undefined) {
    showSnackbar.warn("请先在游戏安装页面登记游戏安装");
    await revealMainWindow();
    return;
  }
  const needsSchemeSwitch =
    installation.schemeId === gameEnum.installation.scheme.CN_OFFICIAL &&
    hasGameAccount.value &&
    account.value.isOfficial !== 1;
  if (needsSchemeSwitch) {
    const { default: useGameLauncherStore } = await import("@store/gameLauncher.js");
    useGameLauncherStore().requestLaunch();
    if (router.currentRoute.value.path !== "/game") await router.push("/game");
    await revealMainWindow();
    return;
  }
  const { launchInstallation } = await import("@utils/game/TGGame.js");
  const launched = hasGameAccount.value
    ? await launchInstallation(installation, account.value, cookie.value)
    : await launchInstallation(installation);
  if (!launched) {
    await revealMainWindow();
  }
}

/**
 * 在实际点击时检查当前登录状态，复用侧边栏的米游社窗口入口。
 * @since Beta v0.14.4
 * @param e - 托盘页面操作事件
 */
async function handleTrayClient(e: Event<TrayClientAction>): Promise<void> {
  if (!hasGameAccount.value) {
    await revealMainWindow();
    showSnackbar.warn("请先登录并选择原神角色");
    return;
  }
  try {
    const { default: mhyClient } = await import("@utils/app/TGClient.js");
    if (!hasGameAccount.value) return;
    await mhyClient.open(e.payload);
  } catch (error) {
    await TGLogger.Error(`[App][tray] 打开${e.payload}失败：${error}`);
    await revealMainWindow();
  }
}

function getSentryFeedbackOptions(): FeedbackInternalOptions {
  return <FeedbackInternalOptions>{
    // 🌗 主题与注入行为
    colorScheme: "system",
    autoInject: true,
    triggerLabel: "",

    // 📝 表单标题与按钮文案
    formTitle: "问题反馈",
    cancelButtonLabel: "取消",
    submitButtonLabel: "提交反馈",
    successMessageText: "感谢您的反馈，我们将尽快处理。",

    // 🧑 用户信息字段
    nameLabel: "反馈人",
    namePlaceholder: "请输入您的姓名或昵称",
    emailLabel: "电子邮箱",
    emailPlaceholder: "请输入您的邮箱地址，以便我们与您联系",

    // 🐛 问题描述字段
    messageLabel: "问题描述",
    messagePlaceholder: "请详细描述您遇到的问题及复现步骤",
    isRequiredLabel: "（必填）",

    // 📸 截图工具相关
    addScreenshotButtonLabel: "添加当前页面截图",
    removeScreenshotButtonLabel: "移除截图",
    highlightToolText: "标记重点区域",
    removeHighlightText: "移除标记",
    hideToolText: "遮挡敏感信息",
  };
}

/**
 * 自定义 URL 协议监听处理
 * @since Beta v0.14.4
 * @param {Event<string>} event - 事件
 * @returns {Promise<void>}
 */
async function handleDpListen(event: Event<string>): Promise<void> {
  const windowGet = getCurrentWindow();
  if (await windowGet.isMinimized()) await windowGet.unminimize();
  if (!(await windowGet.isVisible())) await windowGet.show();
  await windowGet.setFocus();
  const payload = await parseDeepLink(event.payload);
  if (payload === false) {
    showSnackbar.error("无效的 deep link！", 3000);
    await TGLogger.Error("[App][getDeepLink] 无效的 deep link！");
    return;
  }
  await handleDeepLink(payload);
}

/**
 * Yae监听处理
 * @param {Event<TGApp.Plugins.Yae.RsEvent>} event
 * @returns {Promise<void>}
 */
async function handleYaeListen(event: Event<TGApp.Plugins.Yae.RsEvent>): Promise<void> {
  if (event.payload.type === "achievement") {
    await loadYaeAchi(event.payload.uid, JSON.parse(event.payload.data));
    if (!yaeFlag.includes("achievement")) yaeFlag.push("achievement");
  } else if (event.payload.type === "store") {
    await loadYaeBag(event.payload.uid, JSON.parse(event.payload.data));
    if (!yaeFlag.includes("store")) yaeFlag.push("store");
  } else if (event.payload.type === "avatar") {
    await loadYaeAvatar(event.payload.uid, JSON.parse(event.payload.data));
    if (!yaeFlag.includes("avatar")) yaeFlag.push("avatar");
  } else if (event.payload.type === "prop") {
    await loadYaeProp(event.payload.uid, JSON.parse(event.payload.data));
    if (!yaeFlag.includes("prop")) yaeFlag.push("prop");
  }
  if (yaeFlag.length === 4) {
    yaeFlag = [];
    showSnackbar.success(`导入Yae数据完成，即将刷新页面`);
    await showLoading.end();
    await new Promise((resolve) => setTimeout(resolve, 1000));
    window.location.reload();
  }
}

/**
 * @since Beta v0.13.0
 * 导入成就
 * @param {string} uid - 存档UID
 * @param {TGApp.Plugins.Yae.AchiListRes} data - 成就数据
 * @returns {Promise<void>}
 */
async function loadYaeAchi(uid: string, data: TGApp.Plugins.Yae.AchiListRes): Promise<void> {
  console.warn("成就数据", data);
  await showLoading.start("正在导入成就数据", `UID:${maskUid(uid)},数量:${data.length}`);
  await TGLogger.Info(`[App][loadYaeAchi] 开始处理 ${uid} 的 ${data.length} 条成就数据`);
  try {
    const TSUserAchi = (await import("@Sqlm/userAchi.js")).default;
    await TSUserAchi.mergeUiaf(data, Number(uid));
    showSnackbar.success(`成功导入 ${maskUid(uid)} 的 ${data.length}条成就数据`);
    await TGLogger.Info(`[App][loadYaeAchi] 成功导入 ${uid} 的 ${data.length} 条成就数据`);
  } catch (e) {
    console.error(e);
    await TGLogger.Error(`[App][loadYaeAchi] 成就导入失败：${e}`);
  }
}

/**
 * 导入背包数据
 * @since Beta v0.13.0
 * @param {string} uid - 存档UID
 * @param {TGApp.Plugins.Yae.BagListRes} data - 背包数据
 * @returns {Promise<void>}
 */
async function loadYaeBag(uid: string, data: TGApp.Plugins.Yae.BagListRes): Promise<void> {
  const listM = data.filter((i) => i.kind === "material");
  const listW = data.filter((i) => i.kind === "weapon");
  const listR = data.filter((i) => i.kind === "reliquary");
  await TGLogger.Info(`[App][loadYaeBag] 接收到 ${uid} 的背包数据`);
  await TGLogger.Info(
    `[App][loadYaeBag] 材料：${listM.length},武器：${listW.length},圣遗物：${listR.length}`,
  );
  await showLoading.start("正在导入背包数据", `UID:${maskUid(uid)}`);
  try {
    await showLoading.update(`导入${maskUid(uid)}的${listM.length}条材料数据`);
    await loadYaeBagMaterial(uid, listM);
    await showLoading.update(`导入${maskUid(uid)}的${listW.length}条武器数据`);
    await loadYaeBagWeapon(uid, listW);
    await showLoading.update(`导入${maskUid(uid)}的${listR.length}条圣遗物数据`);
    await loadYaeBagRelic(uid, listR);
  } catch (e) {
    console.error(e);
    await TGLogger.Error(`[App][loadYaeBag] 导入背包数据失败：${e}`);
  }
}

/**
 * 导入背包材料数据
 * @param {string} uid - 存档UID
 * @param {Array<TGApp.Plugins.Yae.BagItemMaterial>} list - 材料数据列表
 * @returns {Promise<void>}
 */
async function loadYaeBagMaterial(
  uid: string,
  list: Array<TGApp.Plugins.Yae.BagItemMaterial>,
): Promise<void> {
  const TSUserBagMaterial = (await import("@Sqlm/userBagMaterial.js")).default;
  const result = await TSUserBagMaterial.saveYaeData(Number(uid), list);
  const changed = result.total - result.skip;
  await TGLogger.Info(
    `[App][loadYaeBagMaterial] UID:${uid}, Changed:${changed}, Skip:${result.skip}, Total:${result.total}`,
  );
  showSnackbar.success(`成功导入材料 ${changed} 条，跳过 ${result.skip} 条`);
}

/**
 * 导入背包武器数据
 * @param {string} uid - 存档UID
 * @param {Array<TGApp.Plugins.Yae.BagItemWeapon>} list - 武器数据列表
 * @returns {Promise<void>}
 */
async function loadYaeBagWeapon(
  uid: string,
  list: Array<TGApp.Plugins.Yae.BagItemWeapon>,
): Promise<void> {
  if (list.length === 0) return;
  const TSUserBagWeapon = (await import("@Sqlm/userBagWeapon.js")).default;
  await TSUserBagWeapon.saveYaeData(Number(uid), list);
  await TGLogger.Info(`[App][loadYaeBagWeapon] UID:${uid}，len:${list.length}`);
  showSnackbar.success(`成功导入 ${list.length} 条武器数据`);
}

/**
 * 导入背包圣遗物数据
 * @param {string} uid - 存档UID
 * @param {Array<TGApp.Plugins.Yae.BagItemRelic>} list - 圣遗物数据列表
 * @returns {Promise<void>}
 */
async function loadYaeBagRelic(
  uid: string,
  list: Array<TGApp.Plugins.Yae.BagItemRelic>,
): Promise<void> {
  if (list.length === 0) return;
  const TSUserBagRelic = (await import("@Sqlm/userBagRelic.js")).default;
  await TSUserBagRelic.saveYaeData(Number(uid), list);
  await TGLogger.Info(`[App][loadYaeBagRelic] UID:${uid}，len:${list.length}`);
  showSnackbar.success(`成功导入 ${list.length} 条圣遗物数据`);
}

/**
 * 处理属性
 * @param uid - 用户UID
 * @param data - 属性数据
 * @returns 无返回值
 */
async function loadYaeProp(uid: string, data: TGApp.Plugins.Yae.PropRes): Promise<void> {
  const TSUserBagMaterial = (await import("@Sqlm/userBagMaterial.js")).default;
  for (const [k, v] of Object.entries(data)) {
    await TSUserBagMaterial.saveYaeCoin(Number(uid), Number(k), v);
  }
}

/**
 * 处理角色数据
 * @since Beta v0.14.1
 * @param uid - 用户UID
 * @param data - 角色数据
 * @returns 无返回值
 */
async function loadYaeAvatar(uid: string, data: TGApp.Plugins.Yae.AvatarListRes): Promise<void> {
  console.warn("角色数据", data);
  await showLoading.start("正在导入角色数据", `UID:${maskUid(uid)},数量:${data.length}`);
  await TGLogger.Info(`[App][loadYaeAvatar] 开始处理 ${uid} 的 ${data.length} 个角色`);
  try {
    const TSUserBagAvatar = (await import("@Sqlm/userBagAvatar.js")).default;
    const count = await TSUserBagAvatar.saveYaeData(Number(uid), data);
    if (count === 0) {
      showSnackbar.warn("未识别到已拥有的角色，已跳过角色导入");
      await TGLogger.Warn(`[App][loadYaeAvatar] UID:${uid} 未识别到正式角色，跳过导入`);
      return;
    }
    showSnackbar.success(`成功导入 ${maskUid(uid)} 的 ${count} 个角色`);
    await TGLogger.Info(`[App][loadYaeAvatar] 成功导入 ${uid} 的 ${count} 个角色`);
  } catch (error) {
    console.error(error);
    await TGLogger.Error(`[App][loadYaeAvatar] 角色数据导入失败：${error}`);
  }
}

/**
 * 收到主窗口初始化事件后检查本地数据和启动参数。
 * @since Beta v0.14.4
 */
async function handleAppInit(): Promise<void> {
  void setSentryUser();
  await checkAppLoad();
  const { migrateLegacyGameInstallation } = await import("@utils/game/TGGame.js");
  await migrateLegacyGameInstallation(gameDir.value);
  void event.emitTo({ kind: "App" }, "game-installations-ready").catch((error: unknown) => {
    void TGLogger.Warn(`[game-package] 通知启动清理失败：${error}`);
  });
  await checkDeviceFp();
  try {
    await checkUserDirectory();
  } catch (error) {
    const message = error instanceof Error ? `${error.name}: ${error.message}` : `${error}`;
    await TGLogger.Error(`[App][listenOnInit] ${message}`);
  }
  await checkUpdate();
  try {
    await handleCommands(await getMatches());
  } catch {
    // 冷启动的协议参数可能包含一次性授权码，不输出 CLI 错误正文。
    console.error("获取启动参数异常");
  }
  void showChangelogIfNeeded();
}

/**
 * 在首页读取登录状态前恢复本地账号，不依赖 WebView 缓存或设备指纹请求。
 * @since Beta v0.14.4
 */
async function restoreStartupAccount(): Promise<void> {
  try {
    const appData = await TGSqlite.getAppData();
    databaseAppVersion = appData.find((item) => item.key === "appVersion")?.value;
    const lastUid = appData.find((item) => item.key === "currentUserUid")?.value;
    await userStore.restoreAccount(lastUid ?? uid.value);
    savedUid = lastUid;
  } catch {
    await TGLogger.Error("[App] 读取本地账号失败，保留现有登录状态");
  } finally {
    accountReady.value = true;
  }
}

async function setSentryUser(): Promise<void> {
  const machineId = await core.invoke<string | null>("get_machine_uid").catch(() => null);
  if (machineId) await reportSentryUser({ id: machineId });
}

async function checkAppLoad(): Promise<void> {
  let checkDB: boolean;
  try {
    checkDB = await TGSqlite.check();
  } catch (error) {
    if (error instanceof Error) {
      await TGLogger.Error(`[App][checkAppLoad] ${error.name}: ${error.message}`);
    } else console.error(error);
    throw error;
  }
  if (!checkDB) {
    // @ts-expect-error import.meta
    buildTime.value = import.meta.env.VITE_BUILD_TIME;
    // @ts-expect-error import.meta
    await TGSqlite.update(import.meta.env.VITE_BUILD_TIME);
  } else await TGLogger.Info("[App][checkAppLoad] 数据库已成功加载！");
}

// 检测 deviceFp
async function checkDeviceFp(): Promise<void> {
  const appData = await TGSqlite.getAppData();
  const deviceFind = appData.find((item) => item.key === "deviceInfo");
  if (typeof deviceFind === "undefined") {
    if (deviceInfo.value.device_fp === "0000000000000") {
      const { default: OtherApi } = await import("@req/otherReq.js");
      deviceInfo.value = await OtherApi.fp(deviceInfo.value);
    }
    await TGSqlite.saveAppData("deviceInfo", JSON.stringify(deviceInfo.value));
    return;
  }
  if (JSON.parse(deviceFind.value) !== deviceInfo.value) {
    deviceInfo.value = JSON.parse(deviceFind.value);
  }
}

async function checkUserDirectory(): Promise<void> {
  // 检测用户数据目录
  const appData = await TGSqlite.getAppData();
  const userDirGet = appData.find((item) => item.key === "userDir")?.value;
  if (typeof userDirGet === "undefined") await TGSqlite.saveAppData("userDir", userDir.value);
  else if (userDirGet !== userDir.value) userDir.value = userDirGet;
  await core.invoke("ensure_user_data_dir", { path: userDir.value });
}

async function parseDeepLink(payload: string | Array<string>): Promise<string | false> {
  try {
    if (typeof payload === "string") return payload;
    if (payload.length < 2) return "teyvatguide://";
    return payload[1];
  } catch (e) {
    if (e instanceof Error) {
      await TGLogger.Error(`[App][parseDeepLink] ${e.name}: ${e.message}`);
    } else console.error(e);
    return false;
  }
}

async function handleDeepLink(payload: string): Promise<void> {
  if (payload === "" || payload === "teyvatguide://") return;
  if (
    payload.startsWith("teyvatguide://import_uigf") ||
    payload.startsWith("teyvatguide://import_uiaf")
  ) {
    await toUIAF(payload);
    return;
  }
  if (payload.startsWith("router?path=")) {
    const routerPath = payload.replace("router?path=", "");
    const target = router.resolve(routerPath);
    if (router.currentRoute.value.fullPath === target.fullPath) {
      showSnackbar.warn("已在当前页面！", 3000);
      return;
    }
    await router.push(routerPath);
    window.location.href = target.fullPath;
    return;
  }
}

async function toUIAF(link: string) {
  const url = new URL(link);
  const app = url.searchParams.get("app");
  if (app == null || app === "") {
    await router.push("/achievements");
  } else {
    await router.push("/achievements/?app=" + app);
  }
}

// 检测更新
async function checkUpdate(): Promise<void> {
  // @ts-expect-error import.meta
  if (import.meta.env.MODE !== "production") return;

  let runSilently = autoUpdateDatabase.value;
  try {
    if (!(await TGSqlite.checkUpdate())) return;
    void TGLogger.Info("[App][checkUpdate] 检测到版本更新！").catch(console.error);
    if (!runSilently) {
      const decision = await showDialog.checkF({
        title: "检测到版本更新",
        text: "两个选项都会更新本地数据库。自动更新可在设置中关闭。",
        confirmLabel: "仅本次更新",
        cancelLabel: "以后自动执行",
      });
      if (decision === undefined) {
        showSnackbar.info("可在设置页手动更新数据库", 3000);
        return;
      }
      if (decision === false) {
        autoUpdateDatabase.value = true;
        runSilently = true;
      }
    }
    // @ts-expect-error import.meta
    const currentBuildTime: string = import.meta.env.VITE_BUILD_TIME;
    await TGSqlite.update(currentBuildTime);
    buildTime.value = currentBuildTime;
  } catch (error) {
    showSnackbar.error("数据库更新失败，可在设置中重试", 3000);
    void TGLogger.Error(`[App][checkUpdate] ${String(error)}`).catch(console.error);
    return;
  }

  if (runSilently) return;
  showFeedback.value = true;
  showSnackbar.success("数据库已更新！", 3000);
}

async function showChangelogIfNeeded(): Promise<void> {
  // @ts-expect-error import.meta
  if (import.meta.env.MODE !== "production") return;
  try {
    const currentVersion = await app.getVersion();
    if (lastChangelogVersion.value === "") {
      const databaseComparison =
        databaseAppVersion === undefined
          ? null
          : compareAppVersions(databaseAppVersion, currentVersion);
      if (databaseComparison !== -1) {
        lastChangelogVersion.value = currentVersion;
        return;
      }
    } else {
      const displayedComparison = compareAppVersions(currentVersion, lastChangelogVersion.value);
      if (displayedComparison === -1) {
        lastChangelogVersion.value = currentVersion;
        return;
      }
      if (displayedComparison !== 1) return;
    }
    changelogMounted.value = true;
    showChangelog.value = true;
    lastChangelogVersion.value = currentVersion;
  } catch (error) {
    void TGLogger.Error(`[App][showChangelogIfNeeded] ${String(error)}`).catch(console.error);
  }
}

/**
 * 处理主窗口关闭请求
 * @since Beta v0.8.8
 * @returns {Promise<void>}
 */
async function handleWindowClose(): Promise<void> {
  try {
    // 根据用户设置决定是隐藏到托盘还是退出应用
    if (closeToTray.value) {
      await core.invoke("hide_main_window");
    } else {
      await core.invoke("quit_app");
    }
  } catch (e) {
    if (e instanceof Error) {
      await TGLogger.Error(`[App][handleWindowClose] ${e.name}: ${e.message}`);
    } else console.error(e);
  }
}

// 处理命令行参数
async function handleCommands(cmds: CliMatches): Promise<void> {
  if (cmds.subcommand === null) return;
  void logSentryInfo(`捕获到启动命令 ${cmds.subcommand.name}`);
  // 用户脚本
  if (cmds.subcommand.name === "us") {
    const usMatch = cmds.subcommand.matches;
    await router.push({
      name: "实用脚本",
      query: {
        auto: "true",
        uids: <Array<string>>usMatch.args.uids.value ?? [],
        exit: `${usMatch.args.exit.value ?? false}`,
        skip: `${usMatch.args.skip.value ?? false}`,
      },
    });
  } else if (cmds.subcommand.name === "srs") {
    needResize.value = "true";
  }
}
</script>
<style lang="scss" scoped>
.v-application {
  color: var(--app-page-content);
}

.app-main {
  position: relative;
}

.app-container {
  position: relative;
  z-index: 1;
  height: 100%;
  background: var(--app-page-bg);
  color: var(--app-page-content);
}

.app-page-content {
  position: relative;
  height: 100%;
}

.app-route-view {
  height: 100%;
}

.app-route-enter-active {
  transition:
    opacity var(--motion-duration-normal) var(--motion-ease-decelerate),
    transform var(--motion-duration-normal) var(--motion-ease-decelerate);
}

.app-route-leave-active {
  transition:
    opacity var(--motion-duration-fast) var(--motion-ease-accelerate),
    transform var(--motion-duration-fast) var(--motion-ease-accelerate);
}

.app-route-enter-from {
  opacity: 0;
  transform: translateY(6px);
}

.app-route-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

@media (prefers-reduced-motion: reduce) {
  .app-route-enter-active,
  .app-route-leave-active {
    transition: none;
  }

  .app-route-enter-from,
  .app-route-leave-to {
    transform: none;
  }
}

.app-route-loading {
  display: flex;
  height: 100%;
  align-items: center;
  justify-content: center;
  color: var(--app-page-content);
  font-family: var(--font-text);
  font-size: 14px;
  gap: 12px;
}
</style>
