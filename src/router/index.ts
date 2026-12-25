/**
 * 路由入口
 * @since Beta v0.14.4
 */

import { createRouter, createWebHistory } from "vue-router";

import routes from "./routes.js";

// 非忽略路由在同一页面内参数或查询变更时，由 App.vue 的路由容器键控平滑重建，避免整页 reload 闪烁。
const router = createRouter({ history: createWebHistory(), routes: routes });

export default router;
