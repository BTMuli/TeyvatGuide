<!-- 版块小组件菜单 -->
<template>
  <div class="tgn-container">
    <TGameNavItem
      v-for="navItem in nav"
      :key="navItem.id"
      :label="navItem.name"
      :mini
      class="tgn-nav"
      @click="toNav(navItem)"
    >
      <template #icon>
        <TMiImg :ori="true" :size="28" :src="navItem.icon" alt="navIcon" />
      </template>
    </TGameNavItem>
    <TGameNavItem v-if="hasNav" :mini class="tgn-nav" label="兑换码" @click="tryGetCode">
      <template #icon>
        <v-icon v-if="!loadCode" color="var(--tgc-od-orange)" size="28">mdi-code-tags-check</v-icon>
        <v-progress-circular v-else color="var(--tgc-od-orange)" indeterminate size="28" />
      </template>
    </TGameNavItem>
    <v-menu
      v-if="!hasNav && getRedeemConfig(gid)"
      :closeOnContentClick="false"
      location="bottom start"
      :offset="8"
    >
      <template #activator="{ props: menuProps }">
        <div v-bind="menuProps" class="tgn-redeem-anchor">
          <TGameNavItem :mini class="tgn-nav" label="手动兑换">
            <template #icon>
              <v-icon color="var(--tgc-od-orange)" size="28">mdi-code-braces</v-icon>
            </template>
          </TGameNavItem>
          <button
            aria-label="手动兑换"
            class="tgn-redeem-hit"
            type="button"
            @click.stop="menuProps.onClick"
          />
        </div>
      </template>
      <div class="tgn-redeem"><TRedeemCode :gid /></div>
    </v-menu>
    <ToLivecode
      v-model="showOverlay"
      :actId
      :data="codeData"
      :gid
      :loading="loadCode"
      @refresh="tryGetCode"
    />
  </div>
</template>
<script lang="ts" setup>
import showDialog from "@comp/func/dialog.js";
import showSnackbar from "@comp/func/snackbar.js";
import apiHubReq from "@req/apiHubReq.js";
import OtherApi from "@req/otherReq.js";
import useUserStore from "@store/user.js";
import { emit } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import TGClient from "@utils/app/TGClient.js";
import { createPost } from "@utils/app/TGWindow.js";
import { getRedeemConfig } from "@utils/game/redeemConfig.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef, watch } from "vue";

import TGameNavItem from "./t-game-nav-item.vue";
import TMiImg from "./t-mi-img.vue";
import TRedeemCode from "./t-redeem-code.vue";
import ToLivecode from "./to-livecode.vue";

type TGameNavProps = { gid: number; mini?: boolean };

const props = withDefaults(defineProps<TGameNavProps>(), { gid: 2, mini: false });
const emits = defineEmits<{
  "home-loaded": [gid: number, data: TGApp.BBS.Navigator.HomeData];
}>();

const { isLogin } = storeToRefs(useUserStore());

const actId = ref<string>();
const showOverlay = ref<boolean>(false);
const loadCode = ref<boolean>(false);
const nav = shallowRef<Array<TGApp.BBS.Navigator.Navigator>>([]);
const codeData = shallowRef<Array<TGApp.BBS.Navigator.CodeData>>([]);
const hasNav = computed<TGApp.BBS.Navigator.Navigator | undefined>(() => {
  const liveNames = ["前瞻直播", "前瞻节目", "直播兑换码", "特别节目"];
  const find = nav.value.find((item) => liveNames.includes(item.name));
  if (find) return find;
  return nav.value.find((item) => item.name.includes("前瞻"));
});

onMounted(async () => await loadNav());

watch(
  () => props.gid,
  async () => await loadNav(),
);

async function loadNav(): Promise<void> {
  const gid = props.gid;
  if (gid <= 0) return;
  try {
    const resp = await apiHubReq.home(gid);
    if (gid !== props.gid) return;
    if (resp.retcode !== 0) {
      showSnackbar.error(`加载导航失败：[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[TGameNav][loadNav] 加载导航失败：${resp.retcode} ${resp.message}`);
      return;
    }
    nav.value = resp.data.navigator;
    emits("home-loaded", gid, resp.data);
    if (loadCode.value) loadCode.value = false;
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`加载组件数据失败: ${errMsg}`);
    await TGLogger.Error(`[TGameNav][loadNav] 加载组件数据失败：${e}`);
  }
}

/**
 * 获取兑换码
 * @since Beta v0.13.0
 * @returns {Promise<void>}
 */
async function tryGetCode(): Promise<void> {
  if (loadCode.value) return;
  if (!hasNav.value) {
    codeData.value = [];
    showOverlay.value = true;
    return;
  }
  loadCode.value = true;
  const actIdFind = new URL(hasNav.value.app_path).searchParams.get("act_id");
  if (!actIdFind) {
    loadCode.value = false;
    showSnackbar.warn("未找到活动ID");
    await TGLogger.Warn(`[TGameNav][tryGetCode] 未找到活动ID，链接：${hasNav.value.app_path}`);
    return;
  }
  actId.value = actIdFind;
  try {
    const resp = await OtherApi.code(actIdFind);
    if (resp.data.retcode !== 0) {
      loadCode.value = false;
      showSnackbar.warn(`[${resp.data.retcode}] ${resp.data.message}`);
      await TGLogger.Warn(`[TGameNav][tryGetCode] 获取兑换码失败：${JSON.stringify(resp.data)}`);
      return;
    }
    codeData.value = resp.data.data.code_list;
    console.debug(`[TGameNave][tryGetCode] 兑换码数据：`, codeData.value);
    showSnackbar.success("获取兑换码成功");
    showOverlay.value = true;
    loadCode.value = false;
  } catch (e) {
    loadCode.value = false;
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取兑换码失败: ${errMsg}`);
    await TGLogger.Error(`[TGameNav][tryGetCode] 获取兑换码失败：${e}`);
  }
}

/**
 * 跳转到活动页面
 * @param {TGApp.BBS.Navigator.Navigator} item 导航项
 * @returns {Promise<void>}
 */
async function toNav(item: TGApp.BBS.Navigator.Navigator): Promise<void> {
  if (!isLogin.value) {
    showSnackbar.warn("请先登录");
    return;
  }
  console.debug(`[TGameNav][toNav] 跳转到活动页面：`, item);
  await TGLogger.Info(`[TGameNav][toNav] 打开网页活动 ${item.name}`);
  await TGLogger.Info(`[TGameNav][toNav] ${item.app_path}`);
  const link = new URL(item.app_path);
  const mysList = [
    "https://ys.mihoyo.com",
    "https://act.mihoyo.com",
    "https://webstatic.mihoyo.com",
    "https://bbs.mihoyo.com",
    "https://qaa.miyoushe.com",
    "https://mhyurl.cn",
  ];
  if (link.protocol != "https:") {
    await toBBS(link);
    return;
  }
  // 如果不在上面的域名里面，就直接打开
  if (!mysList.includes(link.origin)) {
    await openUrl(item.app_path);
    return;
  }
  if (item.name === "签到福利" || item.name === "每日签到") {
    await TGClient.open("web_act_thin", item.app_path);
    return;
  }
  const modeCheck = await showDialog.checkF({
    title: "是否采用宽屏模式打开？",
    cancelLabel: "采用竖屏模式",
  });
  if (modeCheck === undefined) {
    showSnackbar.cancel("已取消打开");
    return;
  }
  if (!modeCheck) await TGClient.open("web_act_thin", item.app_path);
  else await TGClient.open("web_act", item.app_path);
}

/**
 * 处理米游社论坛链接
 * @param {URL} link 链接
 * @returns {Promise<void>}
 */
async function toBBS(link: URL): Promise<void> {
  if (link.protocol == "mihoyobbs:") {
    if (link.hostname === "article") {
      const postId = link.pathname.split("/").pop();
      await createPost(<string>postId);
      return;
    }
    if (link.hostname === "forum") {
      const forumId = link.pathname.split("/").pop();
      const localPath = `/posts/forum/${props.gid}/${forumId}`;
      await emit("active_deep_link", `router?path=${localPath}`);
      return;
    }
  }
  showSnackbar.warn(`不支持的链接：${link.href}`);
}
</script>
<style lang="scss" scoped>
@use "@styles/github.styles.scss" as github-styles;

.tgn-container {
  position: relative;
  display: flex;
  padding: 8px;
  gap: 8px;
}

.tgn-redeem-anchor {
  position: relative;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
}

.tgn-redeem-hit {
  position: absolute;
  z-index: 1;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  cursor: pointer;
  inset: 0;

  &:focus-visible {
    outline: 2px solid var(--app-page-content);
    outline-offset: 2px;
  }
}

.tgn-redeem {
  overflow: auto;
  width: min(380px, calc(100vw - 32px));
  max-height: 80vh;
  box-sizing: border-box;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 12px;
  background: var(--app-page-bg);
  box-shadow: 0 4px 16px var(--common-shadow-t-2);
  color: var(--app-page-content);
}

.tgn-nav {
  @include github-styles.github-card;

  img {
    width: 28px;
    height: 28px;
  }
}

.dark .tgn-nav {
  @include github-styles.github-card("dark");
}
</style>
