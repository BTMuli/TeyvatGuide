/**
 * 应用入口
 * @since Beta v0.12.5
 */

import { createApp, defineCustomElement } from "vue";
import { createVuetify } from "vuetify";

import App from "./App.vue";
import TLink from "./components/web/t-link.vue";
import router from "./router/index.js";
import store from "./store/index.js";
import { initSentry, installEarlyVueErrorHandler } from "./utils/system/TGSentry.js";

import "@mdi/font/css/materialdesignicons.css";
import "vuetify/styles";
import "./assets/index.scss";

const app = createApp(App);
const vuetify = createVuetify();

installEarlyVueErrorHandler(app);
customElements.define("t-link", defineCustomElement(TLink));

app.use(router).use(store).use(vuetify).mount("#app");

/**
 * 首屏渲染后在空闲时初始化 Sentry
 * @since Beta v0.14.2
 * @returns 无返回值
 */
function scheduleSentryInit(): void {
  void initSentry({
    app,
    router,
    release: import.meta.env.VITE_SENTRY_RELEASE,
    environment: process.env.NODE_ENV,
    commitHash: import.meta.env.VITE_COMMIT_HASH,
    buildTime: import.meta.env.VITE_BUILD_TIME,
  });
}

if ("requestIdleCallback" in window) {
  window.requestIdleCallback(scheduleSentryInit, { timeout: 1500 });
} else {
  setTimeout(scheduleSentryInit, 200);
}
