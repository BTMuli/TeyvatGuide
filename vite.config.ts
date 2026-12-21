/**
 * vite 配置文件
 * @since Beta v0.14.4
 */

import { fileURLToPath } from "node:url";

import { sentryVitePlugin } from "@sentry/vite-plugin";
import vue from "@vitejs/plugin-vue";
import postcssPresetEnv from "postcss-preset-env";
import { defineConfig, normalizePath } from "vite";
import VueDevtools from "vite-plugin-vue-devtools";
import vuetify from "vite-plugin-vuetify";

import pkgJson from "./package.json" with { type: "json" };

const host = process.env.TAURI_DEV_HOST;
const publicDir = normalizePath(fileURLToPath(new URL("./public", import.meta.url)));

const sentryRelease = process.env.VITE_SENTRY_RELEASE || `TeyvatGuide@${pkgJson.version}`;

// https://vitejs.dev/config/
export default defineConfig(({ command }) => ({
  define: { proEnv: process.env },
  plugins: [
    vue(),
    vuetify({ styles: true }),
    VueDevtools(),
    sentryVitePlugin({
      org: "teyvat-guide",
      project: "teyvat-guide",
      authToken: process.env.SENTRY_AUTH_TOKEN ?? "",
      disable: process.env.TG_SKIP_SENTRY_UPLOAD === "true",
      release: {
        name: sentryRelease,
        setCommits: { auto: true },
      },
    }),
  ],
  resolve: {
    alias: {
      "@/": "/src/",
      "@styles/": "/src/assets/styles/",
      "@comp/": "/src/components/",
      "@enum/": "/src/enum/",
      "@hooks/": "/src/hooks/",
      "@Bili/": "/src/plugins/Bili/",
      "@Hutao/": "/src/plugins/Hutao/",
      "@Mys/": "/src/plugins/Mys/",
      "@Sql/": "/src/plugins/Sqlite/",
      "@Sqlm/": "/src/plugins/Sqlite/modules/",
      "@store/": "/src/store/modules/",
      "@utils/": "/src/utils/",
      "@req/": "/src/request/",
    },
  },
  optimizeDeps: { entries: ["index.html"] },
  server: {
    port: 4000,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 4001 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/temp/**", `${publicDir}/**`] },
  },
  build: {
    chunkSizeWarningLimit: 8192,
    reportCompressedSize: false,
    sourcemap: true,
  },
  css: {
    postcss: {
      plugins: [
        postcssPresetEnv({
          stage: 2,
          features: {
            "color-function": true,
            "cascade-layers": command === "build",
          },
        }),
      ],
    },
  },
}));
