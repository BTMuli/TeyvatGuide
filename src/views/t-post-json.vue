<template>
  <TSwitchTheme />
  <TPinWin />
  <div class="tpj-page">
    <v-expansion-panels>
      <v-expansion-panel>
        <template #title>
          <div class="tpj-title">帖子返回内容 JSON</div>
        </template>
        <template #text>
          <div class="tpj-box">
            <button
              aria-label="复制全部内容到剪贴板"
              class="tg-icon-button tpj-box-copy"
              title="复制全部内容到剪贴板"
              type="button"
              @click="copyContent(jsonData)"
            >
              <v-icon aria-hidden="true" small>mdi-content-copy</v-icon>
            </button>
            <VueJsonPretty
              :data="JSON.parse(JSON.stringify(jsonData))"
              :show-icon="true"
              :show-length="true"
              :show-line="true"
              :show-line-number="true"
              :show-double-quotes="true"
              :show-key-value-space="true"
              :collapsed-on-click-brackets="true"
              :deep="2"
              :theme="jsonTheme"
            />
          </div>
        </template>
      </v-expansion-panel>
      <v-expansion-panel>
        <template #title>
          <div class="tpj-title">帖子解析内容 JSON</div>
        </template>
        <template #text>
          <div class="tpj-box">
            <button
              aria-label="复制全部内容到剪贴板"
              class="tg-icon-button tpj-box-copy"
              title="复制全部内容到剪贴板"
              type="button"
              @click="copyContent(parseData)"
            >
              <v-icon aria-hidden="true" small>mdi-content-copy</v-icon>
            </button>
            <VueJsonPretty
              :data="parseData"
              :show-icon="true"
              :show-length="true"
              :show-line="true"
              :show-line-number="true"
              :show-double-quotes="true"
              :show-key-value-space="true"
              :collapsed-on-click-brackets="true"
              :deep="2"
              :theme="jsonTheme"
            />
          </div>
        </template>
      </v-expansion-panel>
    </v-expansion-panels>
  </div>
</template>
<script lang="ts" setup>
import TPinWin from "@comp/app/t-pinWin.vue";
import TSwitchTheme from "@comp/app/t-switchTheme.vue";
import showLoading from "@comp/func/loading.js";
import showSnackbar from "@comp/func/snackbar.js";
import postReq from "@req/postReq.js";
import useAppStore from "@store/app.js";
import useUserStore from "@store/user.js";
import { getLTokenCookie } from "@utils/account/accountCookie.js";
import TGHttps from "@utils/network/TGHttps.js";
import TGLogger from "@utils/system/TGLogger.js";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, shallowRef } from "vue";
import VueJsonPretty from "vue-json-pretty";
import "vue-json-pretty/lib/styles.css";
import { useRoute } from "vue-router";

const { theme } = storeToRefs(useAppStore());
const { cookie } = storeToRefs(useUserStore());
const postId = Number(useRoute().params.post_id);
const isEmpty = ref<boolean>(false);
const jsonData = shallowRef<TGApp.BBS.Post.FullData>();
const parseData = shallowRef<Array<TGApp.BBS.SctPost.Base>>();
const jsonTheme = computed<"dark" | "light">(() => (theme.value === "dark" ? "dark" : "light"));

onMounted(async () => {
  await showLoading.start(`正在获取帖子数据`);
  if (!postId) {
    await showLoading.empty("未获取到PostID");
    return;
  }
  let ck: TGApp.App.Account.LoginCookie | undefined = undefined;
  if (cookie.value) ck = getLTokenCookie(cookie.value);
  try {
    const resp = await postReq.post(postId, ck);
    if (resp.retcode !== 0) {
      await showLoading.empty("获取数据失败", `[${resp.retcode}]${resp.message}`);
      showSnackbar.error(`[${resp.retcode}]${resp.message}`);
      await TGLogger.Warn(`[${postId}]获取帖子数据失败：${resp.retcode} ${resp.message}`);
      return;
    }
    jsonData.value = resp.data.post;
  } catch (e) {
    const errMsg = TGHttps.getErrMsg(e);
    await showLoading.empty("获取数据失败", errMsg);
    showSnackbar.error(errMsg);
    await TGLogger.Error(`[${postId}]获取帖子数据失败：${errMsg}`);
    return;
  }
  await showLoading.update("正在渲染帖子数据");
  try {
    parseData.value = JSON.parse(jsonData.value.post.content);
  } catch (err) {
    try {
      parseData.value = JSON.parse(jsonData.value.post.structured_content);
    } catch (e) {
      isEmpty.value = true;
      await TGLogger.Error(`[${postId}]解析帖子数据失败：${e}`);
    }
    console.warn(`[${postId}]解析帖子数据失败：${err}`);
  }
  await showLoading.end();
});

async function copyContent(jsonData: unknown): Promise<void> {
  try {
    await navigator.clipboard.writeText(JSON.stringify(jsonData, null, 2));
    showSnackbar.success("已复制帖子返回内容 JSON 到剪贴板");
  } catch (err) {
    showSnackbar.error("复制失败，请稍后重试");
    await TGLogger.Error(`[${postId}]复制帖子返回内容 JSON 失败：${err}`);
  }
}
</script>
<style lang="scss" scoped>
@media (prefers-reduced-motion: reduce) {
  .tpj-box-copy {
    transition: none;
  }
}

.tpj-page {
  width: 800px;
  margin: 0 auto;
  font-family: var(--font-text);
}

.tpj-title {
  color: var(--common-text-title);
  font-family: var(--font-title);
  font-size: 20px;
  font-weight: normal;
}

.tpj-box {
  position: relative;
  width: 100%;
  max-width: 100%;
  box-sizing: border-box;
  padding: 12px;
  border-radius: 4px;
  background: var(--box-bg-1);
}

.tpj-box-copy {
  position: absolute;
  z-index: 1;
  top: 8px;
  right: 8px;
  display: flex;
  width: 24px;
  height: 24px;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  color: var(--common-text-title);
  cursor: pointer;
  transition: background-color var(--motion-duration-fast) var(--motion-ease-standard);
}
</style>
