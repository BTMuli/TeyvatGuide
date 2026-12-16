/**
 * 祈愿记录页的胡桃云祈愿数据同步。
 * @since Beta v0.14.2
 */

import type { UgoHutaoMode } from "@comp/userGacha/ugo-hutao-du.vue";
import { useHutaoDesktopGacha } from "@hooks/useHutaoDesktopGacha.js";
import { HUTAO_DELETE_ENABLED } from "@Hutao/request/desktop.js";
import useHutaoStore from "@store/hutao.js";
import { storeToRefs } from "pinia";
import { ref, watch } from "vue";
import type { Ref } from "vue";

/**
 * 胡桃云同步域依赖的共享状态与跨域回调。
 * @since Beta v0.14.2
 */
type HutaoGachaSyncDeps = {
  /** Yatta 元数据缓存 */
  yattaData: Ref<Array<TGApp.Plugins.Yatta.ConvertData>>;
  /** 拉取 Yatta 元数据 */
  loadYatta: () => Promise<void>;
  /** 刷新本地祈愿记录列表 */
  refreshRecords: () => Promise<void>;
};

/**
 * 创建仅使用浏览器授权的胡桃云祈愿数据同步。
 * @since Beta v0.14.2
 * @param deps - 共享状态依赖与跨域回调
 * @returns 胡桃云浮层状态、登录态与同步入口
 */
export function useHutaoGachaSync(deps: HutaoGachaSyncDeps) {
  const hutaoStore = useHutaoStore();
  const { isLogin: isLoginHutao, userName, sessionId } = storeToRefs(hutaoStore);
  const desktopGacha = useHutaoDesktopGacha(deps);
  const hutaoShow = ref<boolean>(false);
  const htMode = ref<UgoHutaoMode>("download");

  watch(
    sessionId,
    () => {
      hutaoShow.value = false;
    },
    { flush: "sync" },
  );

  /**
   * 打开胡桃云祈愿上传浮层。
   * @since Beta v0.14.2
   */
  function tryUploadGacha(): void {
    if (!isLoginHutao.value) return;
    htMode.value = "upload";
    hutaoShow.value = true;
  }

  /**
   * 打开胡桃云祈愿下载浮层。
   * @since Beta v0.14.2
   */
  function tryDownloadGacha(): void {
    if (!isLoginHutao.value) return;
    htMode.value = "download";
    hutaoShow.value = true;
  }

  /**
   * 仅在用户明确点击删除时申请删除权限，再读取云端备份列表。
   * @since Beta v0.14.2
   */
  async function tryDeleteGacha(): Promise<void> {
    if (!HUTAO_DELETE_ENABLED || !isLoginHutao.value) return;
    if (!(await hutaoStore.authorizeDelete())) return;
    if (!hutaoStore.isLogin) return;
    htMode.value = "delete";
    hutaoShow.value = true;
  }

  /**
   * 处理胡桃云浮层选择的 UID 列表。
   * @since Beta v0.14.2
   * @param uids - 选中的 UID 列表
   * @param mode - 同步模式
   */
  async function handleHutaoDu(uids: Array<string>, mode: UgoHutaoMode): Promise<void> {
    if (!hutaoShow.value || mode !== htMode.value || !isLoginHutao.value) return;
    if (mode === "upload") await desktopGacha.upload(uids);
    if (mode === "download") await desktopGacha.download(uids);
    if (mode === "delete") await desktopGacha.delete(uids);
  }

  return {
    hutaoShow,
    htMode,
    userName,
    isLoginHutao,
    tryUploadGacha,
    tryDownloadGacha,
    tryDeleteGacha,
    handleHutaoDu,
  };
}
