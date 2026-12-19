<!-- 游戏扫码登录浮窗 -->
<template>
  <TopOverlay
    v-model="model"
    :titleId
    blurVal="20px"
    class="tog-overlay"
    closeAriaLabel="关闭米游社扫码登录"
    panelWidth="360px"
    shareAriaLabel="生成扫码卡片分享图"
    shareCaption="米游社扫码登录"
    shareTitle="tco-gameLogin"
  >
    <template #icon>
      <img alt="" class="tog-icon" src="/platforms/mhy/mys.webp" />
    </template>
    <template #header>
      <div class="tog-heading">
        <h2 :id="titleId" class="tog-title">米游社扫码登录</h2>
        <span class="tog-hint">仅登录米游社账号，不影响游戏客户端登录</span>
      </div>
    </template>
    <div class="tog-mid">
      <QrcodeVue
        v-if="codeUrl"
        :background="'var(--tgc-white-1)'"
        :foreground="'var(--tgc-dark-7)'"
        :value="codeUrl"
        class="tog-qr"
        render-as="svg"
      />
      <div v-else class="tog-loading">
        <v-progress-circular color="var(--tgc-od-blue)" indeterminate size="28" />
        <span>正在生成二维码…</span>
      </div>
    </div>
  </TopOverlay>
</template>
<script lang="ts" setup>
import TopOverlay from "@comp/app/top-overlay.vue";
import showSnackbar from "@comp/func/snackbar.js";
import passportReq from "@req/passportReq.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import QrcodeVue from "qrcode.vue";
import { onUnmounted, ref, useId, watch } from "vue";

type ToGameLoginEmits = { success: [data: TGApp.App.Account.Cookie] };

// eslint-disable-next-line no-undef
let cycleTimer: NodeJS.Timeout | null = null;

const model = defineModel<boolean>({ default: false });
const emits = defineEmits<ToGameLoginEmits>();
const titleId = useId();
const codeGid = ref<number>(7);
const codeUrl = ref<string>();
const codeTicket = ref<string>("");
let lastLoggedStatus: TGApp.BBS.GameLogin.GetLoginStatusData["status"] | null = null;
let qrLoginActive = false;

watch(
  () => model.value,
  async () => {
    if (model.value) {
      qrLoginActive = true;
      await TGLogger.Info("[用户登录][扫码] 开始扫码登录");
      await freshQr();
      if (cycleTimer) {
        clearInterval(cycleTimer);
        cycleTimer = null;
      }
      cycleTimer = setInterval(cycleGetDataGame, 1000);
    } else {
      if (cycleTimer) clearInterval(cycleTimer);
      cycleTimer = null;
      if (qrLoginActive) {
        await TGLogger.Info("[用户登录][扫码] 扫码登录已取消");
        qrLoginActive = false;
      }
    }
  },
);

watch(
  () => codeGid.value,
  async () => {
    await freshQr();
    if (cycleTimer) clearInterval(cycleTimer);
    cycleTimer = setInterval(cycleGetDataGame, 1000);
  },
);

async function freshQr(): Promise<void> {
  let resp: TGApp.BBS.GameLogin.GetLoginQrResponse | undefined;
  lastLoggedStatus = null;
  await TGLogger.Info("[用户登录][扫码][freshQr] 开始获取二维码");
  try {
    resp = await passportReq.qrLogin.create();
    if (resp.retcode !== 0) {
      showSnackbar.error(`[${resp.retcode}] ${resp.message}`);
      await TGLogger.Warn(`[用户登录][扫码][freshQr] 获取二维码失败，retcode=${resp.retcode}`);
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`创建二维码失败：${errMsg}`);
    await TGLogger.Error("[用户登录][扫码][freshQr] 创建二维码异常");
    return;
  }
  codeUrl.value = resp.data.url;
  codeTicket.value = resp.data.ticket;
  await TGLogger.Info("[用户登录][扫码][freshQr] 获取二维码成功");
}

async function cycleGetDataGame(): Promise<void> {
  let res: TGApp.BBS.GameLogin.GetLoginStatusResponse | undefined;
  try {
    res = await passportReq.qrLogin.query(codeTicket.value);
    if (res.retcode !== 0) {
      showSnackbar.error(`[${res.retcode}] ${res.message}`);
      if (res.retcode === -106) {
        await TGLogger.Warn("[用户登录][扫码][query] 二维码已过期，重新获取");
        await freshQr();
      } else {
        await TGLogger.Warn(`[用户登录][扫码][query] 获取登录状态失败，retcode=${res.retcode}`);
        if (cycleTimer) clearInterval(cycleTimer);
        cycleTimer = null;
        qrLoginActive = false;
        model.value = false;
      }
      return;
    }
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    showSnackbar.error(`获取登录状态失败：${errMsg}`);
    await TGLogger.Error("[用户登录][扫码][query] 获取登录状态异常");
    return;
  }
  if (res.data.status !== lastLoggedStatus) {
    await TGLogger.Info(`[用户登录][扫码][query] 登录状态变更：${res.data.status}`);
    lastLoggedStatus = res.data.status;
  }
  if (
    res.data.status === "Init" ||
    res.data.status === "Created" ||
    res.data.status === "Scanned"
  ) {
    return;
  }
  if (res.data.status === "Confirmed") {
    if (cycleTimer) clearInterval(cycleTimer);
    cycleTimer = null;
    const token = res.data.tokens?.[0]?.token;
    const userInfo = res.data.user_info;
    if (!token || !userInfo?.aid || !userInfo.mid) {
      await TGLogger.Error("[用户登录][扫码][token] 登录凭证交换失败：响应数据不完整");
      qrLoginActive = false;
      model.value = false;
      return;
    }
    const uid = String(userInfo.aid);
    const ck: TGApp.App.Account.Cookie = {
      account_id_v2: uid,
      ltuid_v2: uid,
      stuid: uid,
      mid: userInfo.mid,
      cookie_token_v2: "",
      stoken: token,
      ltoken_v2: "",
    };
    await TGLogger.Info("[用户登录][扫码][token] 登录凭证交换成功");
    qrLoginActive = false;
    emits("success", ck);
    model.value = false;
  }
}

onUnmounted(() => {
  if (cycleTimer !== null) clearInterval(cycleTimer);
  cycleTimer = null;
});
</script>
<style lang="scss" scoped>
.tog-overlay {
  :deep(.tolp-icon) {
    width: auto;
    height: auto;
    border-radius: 0;
    background: none;
  }
}

.tog-icon {
  width: 28px;
  height: 28px;
  border-radius: 4px;
  object-fit: cover;
}

.tog-heading {
  display: flex;
  min-width: 0;
  flex: 1;
  flex-direction: column;
  gap: 2px;
}

.tog-title {
  margin: 0;
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 18px;
  font-weight: normal;
  line-height: 24px;
}

.tog-hint {
  color: var(--box-text-4);
  font-size: 12px;
  line-height: 16px;
}

.tog-mid {
  display: flex;
  width: 280px;
  height: 280px;
  box-sizing: border-box;
  align-items: center;
  justify-content: center;
  padding: 12px;
  border: 1px solid var(--common-shadow-2);
  border-radius: 8px;
  margin: 0 auto;
  background: var(--tgc-white-1);
}

.tog-qr {
  width: 256px;
  height: 256px;
}

.tog-loading {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--tgc-dark-7);
  font-size: 13px;
  gap: 8px;
}
</style>
