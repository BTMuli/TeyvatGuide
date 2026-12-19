# 界面切换与动效规则

适用于全仓库所有页面的路由切换、标签/窗口切换、浮层弹窗、视图模式切换、折叠展开与微交互动效。

**动效服务于空间定位与状态反馈，保持克制、流畅、高性能，并尊重系统减弱动态效果设置。**

## 保留边界（「我的角色」界面豁免）

- **豁免范围**：「我的角色」界面（`/user/characters`，对应 `src/pages/User/Characters.vue` 与
  `src/components/userAvatar/*`）的既有 UI 与切换效果（卡片布局切换、名片灰度悬停过渡、
  `TuaDetailOverlay` 通过 `TOverlay` 呈现的进出场动画、角色栏/左右切换以及 TPS 视图切换）保持原样，
  不得在通用动效重构中被修改或覆盖。
- 共享基础组件（如 `src/components/app/t-overlay.vue`）在升级其他页面或 `TopOverlay` 动效时，必须通过
  显式参数或变体隔离，确保 `TuaDetailOverlay` 的现有切换效果完全不变。

## 动效语义 Token

统一在 `src/assets/index.scss` 的 `:root` 中维护全局动效 token，不在组件内散落随意时长或夸张弹簧曲线：

| Token                      | 默认值                           | 适用场景                                     |
| -------------------------- | -------------------------------- | -------------------------------------------- |
| `--motion-duration-fast`   | `140ms`                          | 悬停、按压、芯片选中、图标旋转、焦点反馈     |
| `--motion-duration-normal` | `220ms`                          | 路由切换、Tab/内容切换、列表模式切换、折叠   |
| `--motion-duration-slow`   | `320ms`                          | 遮罩显隐、大型面板、背景图层淡入淡出         |
| `--motion-ease-standard`   | `cubic-bezier(0.33, 0, 0.67, 1)` | 状态切换、视图/卡片过渡、背景变化            |
| `--motion-ease-decelerate` | `cubic-bezier(0.1, 0.9, 0.2, 1)` | 入场动画（快进慢停，贴合 Fluent 2 入场曲线） |
| `--motion-ease-accelerate` | `cubic-bezier(0.7, 0, 1, 0.5)`   | 退场动画（干脆收起）                         |

## 高性能与 Stylelint 约束

- 遵循 `stylelint-high-performance-animation`：动效仅驱动 `transform`、`opacity`（以及局部明确的
  `filter`、`clip-path`）；禁止在 `transition` 或 `@keyframes` 中动画 `width`、`height`、`top`、
  `left`、`margin`、`padding`。
- 折叠/展开容器采用 `grid-template-rows: 0fr` ↔ `1fr` 配合内层 `overflow: hidden` 实现平滑高度展开
  （参考 `src/components/userCalc/uc-material-cost-list.vue`）。
- 禁止使用宽泛的 `transition: all ...`，必须显式声明需要过渡的属性（例如
  `opacity`、`transform`、`background-color`、`border-color`、`box-shadow`）。

## 各类切换场景规范

### 1. 路由切换与同路由导航

- `src/App.vue` 的 `<router-view>` 配合轻量 `<Transition mode="out-in">`（淡入淡出 + 微幅纵向位移），
  使页面切换顺滑且不阻断交互。
- 过渡类只在进入/离开激活态期间应用 `transform`，结束后不保留 `transform`，避免影响页面内 `position: fixed`
  组件（如 `v-app-bar`、`TBackTop`、`TFloatingToc`、`TPinWin`）的定位上下文。
- 清理 `src/router/index.ts` 中不必要的整页 `window.location.reload()`：当目标路由与当前路由同名且页面已通过
  `watch(() => route.params / route.query)` 响应式刷新时，不再触发白屏整页重载。

### 2. Tab、`v-window` 与主从详情切换

- 水平 `v-tabs` 搭配 `v-window` 保持同向平缓切换；**垂直侧栏 `v-tabs`**（如 `Abyss`、`Combat`、
  `Challenge` 等）禁止直接套用水平横向滑动的 `v-window` 默认过渡，应使用淡入淡出或纵向微位移切换。
- 主从目录切换右侧详情（如 `WIKI/*` 图鉴、`PageAchi` 成就列表等）时，为详情内容或切换区提供轻量淡入/微位移
  过渡（或稳定的局部骨架过渡），避免大面积生硬闪切；切忌对大型滚动虚拟列表强加卡顿重动画。

### 3. 浮层、弹窗与面板

- `TOverlay` 保留默认经典缩放行为以兼容「我的角色」`TuaDetailOverlay`；新增或提供 `motion="fluent"` 变体，
  由 `TopOverlay` 与现代浮层默认启用：遮罩平顺淡入，面板采用 `opacity` + `scale(0.96 -> 1)` +
  `translateY(8px -> 0)`，退场柔和收起，避免 `scale(1.5)` / `scale(0)` 突变。
- 函数式全局组件（`dialog.vue`、`loading.vue`、`snackbar.vue`、`geetest.vue`、`hyperlink.vue`）统一使用
  Vue 3 标准过渡类名（`-enter-from` / `-leave-to`）和 Fluent 2 时长曲线，同时保持调用方 Promise 等待关闭的
  时序契约不被破坏。
- `t-backTop.vue` 等遗留组件必须修复 Vue 2 残余过渡类名（`.fade-enter` → `.fade-enter-from`）。

### 4. 微交互、状态切换与列表

- 按钮、侧栏导航、卡片、折叠面板与浮动工具按钮使用 `var(--motion-duration-fast)` 配合 `background-color`、
  `border-color`、`transform` 微反馈；禁止超长（≥ 500ms）装饰性延迟。
- 少量可见项的增删重排可使用 `<TransitionGroup>`；超长列表与截图区域（`generateShareImg` / `TGShare.modern`
  目标节点）在截图态下不得依赖未完成的过渡帧。

## 无障碍降级（强制）

- 所有新增或修改的 `<Transition>`、`@keyframes` 与非瞬时 `transition` 必须配套
  `@media (prefers-reduced-motion: reduce)`，将动画禁用或降为 `0.01ms`（保证 Vue `transitionend` 事件仍可
  按预期触发而不卡死关闭逻辑）。
- JS 触发平滑滚动时（如回顶、目录定位）必须检测 `window.matchMedia("(prefers-reduced-motion: reduce)").matches`，
  为真时改用 `"instant"`。
