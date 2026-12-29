---
name: fluent2-design
description: Apply the Fluent 2 UI/UX design language to TeyvatGuide's Vue/Vuetify interface. Use when designing, building, or reviewing UI visuals in this repository — colors, typography, spacing, corner radius, borders, elevation, and component styling — or when mapping Fluent 2 tokens onto the existing CSS variables and Vuetify components.
---

# Fluent 2 设计规范

将 Microsoft Fluent 2 的结构层级、交互状态与排版节奏应用于 TeyvatGuide 的 Vue + Vuetify + SCSS 桌面
界面，同时沿用仓库现有的原神主题色、One Dark 语义色与全局字体体系，避免视觉风格割裂。

## 核心原则

1. 语义优先：优先复用仓库现有语义变量表达背景、前景、描边与状态，不散落裸色值；确需局部写死 hex 时
   必须使用 8 位 RGBA 格式（`#rrggbbaa`），满足 Stylelint 校验。
2. 中性表面为主、克制强调：页面与卡片以既有暖米白（浅色）/ 冷灰蓝（深色）语义表面为主，强调色仅用于
   主操作、标题与状态提示，不铺设大面积高饱和色块。
3. 4px 间距系统：gap、margin、padding 等间距尽量取 4 的倍数；信息密集桌面界面以 4/8/12/16px 为主，
   2px/6px 仅用于微调与图标对齐。
4. 圆角克制：border-radius 尽量取 4 的倍数；默认 4px，微徽章 2px，卡片/大面板 8px，浮层 12px，头像
   50%，不滥用胶囊形。
5. 深浅双主题：每个新增颜色与局部覆写同时保证浅色与深色可读性，禁止只验证单一主题。
6. 布局解释信息：避免不必要的辅助标签与说明，让分组、层级与位置表达关系；保留必要信息与可访问性，
   详见[界面信息与辅助文案规则](../../rules/ui-content-rules.md)。
7. 动效协调克制：路由、Tab、浮层与交互切换遵循[界面切换与动效规则](../../rules/ui-motion-rules.md)，
   并统一使用全局动效 token。

## 颜色

- 仓库现有全局变量清单与 Fluent 2 对照参考见 [references/tokens.md](references/tokens.md)。
- 优先复用 `src/assets/index.scss`、`src/assets/themes/default.scss`、`src/assets/themes/dark.scss`
  中已有的全局语义变量：
  - 页面与侧栏：`--app-page-bg`、`--app-page-content`、`--app-side-bg`、`--app-side-content`、
    `--app-scroll-bg`；
  - 容器与文本：`--box-bg-1`～`--box-bg-4`、`--common-text-title`、`--box-text-1` / `--box-text-2` /
    `--box-text-4` / `--box-text-7` / `--box-text-8`；**禁止使用未定义的 `--common-text-sub`**；
  - 按钮与浮层：`--tgc-btn-1`、`--btn-text`、`--dialog-header-bg`、`--dialog-footer-bg`；
  - 边框与投影：`--common-shadow-1` / `--common-shadow-2` / `--common-shadow-4`（浅色黑色半透明、
    深色白色半透明）；
  - 强调与状态：原神黄（`--tgc-yellow-1/2/3`）与 One Dark 语义色（`--tgc-od-orange`、
    `--tgc-od-red`、`--tgc-od-blue`、`--tgc-od-green`、`--tgc-od-purple`、`--tgc-od-white`），以及
    主题滤镜 `--icon-filter`、`--gs-filter`。
- 默认不得把页面、功能或组件专用的样式变量写入 `src/assets`。先复用现有全局语义变量；确需功能级映射
  时，在该功能的根组件或当前组件内定义局部变量，并在同一作用域完成浅色默认值与 `.dark` / `html.dark`
  深色映射。
- 只有用户明确要求全局 token，或该变量已被确认会跨多个独立功能复用时，才在
  `src/assets/themes/default.scss` 与 `src/assets/themes/dark.scss` 中成对新增语义变量。
- 可按邻近组件风格复用 `src/assets/styles/utils.scss`（如 `overlay-primary-button`）或
  `src/assets/styles/github.styles.scss`（`github-card` 等）。
- 正文对比度：正文 ≥ 4.5:1，大号文本（≥24px 常规或 ≥18.5px 加粗）≥ 3:1。

## 排版

- 沿用仓库字体变量 `--font-text`（正文与控件）与 `--font-title`（标题，JetBrains Mono Bold + Genshin），
  不引入 Segoe UI。
- **`--font-title` 字重约束**：使用 `font-family: var(--font-title)` 的元素必须保持
  `font-weight: normal`（详见[TypeScript 与 Vue 规则](../../rules/typescript-rules.md)），禁止叠加
  `600`/`700` 造成字体发虚；仅在使用 `--font-text` 的子标题或强调数值时按需使用 `font-weight: 600` 或
  `500`。
- 常用字号与行高参考桌面紧凑层级：微角标 `10px/14px`；次级/元信息 `12px/16px`；正文与表单
  `14px/20px`（次要说明可 `13px/20px`）；卡片/二级标题 `16px/22px`；面板/工具栏主标题
  `18px–20px`（行高 `24px–28px`）；大型页头 `24px–28px`。
- 界面文案以中文为主，UID/UIGF/UIAF 等英文缩写保留标准大小写，避免无意义的全大写装饰（并留意 Vuetify
  `v-btn` 等默认样式对英文文本的大小写变换）。

## 间距

- 以 4px 为基准，高频使用紧凑桌面档位：`4px` / `8px` / `12px` / `16px`（大型页头或空状态用 `24px`）。
  组件内部间距常用 `4px–8px`，紧凑列表/卡片内边距 `8px–12px`，大卡片/浮层面板内边距 `16px`，页面主区块
  间隔 `8px–16px`。
- 用间距和表面底色层级（如 `--app-page-bg` 与 `--box-bg-1/2`）建立分组关系，优先留白和底色分层而不
  堆砌分隔线。

## 圆角与描边

- 圆角：`4px`（按钮、输入框、列表项、小标签，主力档位）；`2px`（微角标/状态标记）；`8px`（卡片、大区
  块容器）；`12px`（`TopOverlay` 面板、菜单、popover）；`50%`（圆形头像、圆按钮）。
- 贴屏幕边缘或同一容器内多元素拼接处（如 `v-btn-toggle` 内部相邻边、卡片内贴边封面）避免多余内圆角。
- 描边：常规边界 `1px solid var(--common-shadow-1)`，悬停/选中或容器强调边界 `1px solid var(--common-shadow-2)`，
  空状态虚线框 `1px dashed var(--common-shadow-1)`；键盘 `:focus-visible` 焦点环常用 `2px` 实线
  （`var(--tgc-od-blue)`、`var(--common-text-title)` 或 `var(--tgc-od-orange)`）。

## 组件（Vuetify 与容器）

- Vuetify 组件圆角收敛到 `4px` / `8px` / `12px`，常规操作按钮不滥用 `:rounded="true"` / `rounded="pill"`
  胶囊形（纯图标圆形按钮，或高难挑战顶栏用于区分跨模块跳转与页内操作的圆角按钮等明确层级设计除外）；
  不使用未定义的 `--common-text-sub` / `--common-shadow-6`。
- 按钮层级：
  - 主操作：常用 `variant="flat"` 搭配 `background: var(--tgc-btn-1); color: var(--btn-text)`（`TopOverlay`
    `#footer` 中的 `variant="flat"` 按钮已由公共面板自动应用 `utils.overlay-primary-button`；部分亮色强调按钮
    可用 `color="var(--tgc-yellow-3)"` 搭配深色文字）；
  - 次要操作：`variant="tonal"`、`variant="text"` 或 `variant="outlined"`；
  - 危险操作：文本或图标搭配 `var(--tgc-od-red)`。
- 表单控件（`v-text-field`、`v-select`、`v-number-input`）统一使用 `variant="outlined"` 与
  `density="compact"`（配合 `hide-details`）；`v-btn-toggle` 常用 `density="compact"`、`4px` 圆角及清晰
  选中态。
- 列表与卡片的 hover / selected 背景优先使用 `--box-bg-2` / `--box-bg-3` / `--box-bg-4` 或
  `--common-shadow-1` / `--common-shadow-2`（可搭配 `border-color: var(--common-shadow-2)`），不用整块
  高饱和色。
- 浮层外框使用 `12px` 圆角并配合阴影，内部卡片使用 `8px` 圆角。
- 消息反馈统一用 `showSnackbar`（`src/components/func/snackbar.ts`），弹层统一用 `TopOverlay`
  （`src/components/app/top-overlay.vue`），轻量确认/输入用 `showDialog`（`src/components/func/dialog.ts`）；
  不使用 `v-dialog`、`v-alert`、`v-snackbar`。详见[界面反馈与浮层规则](../../rules/ui-components-rules.md)。
- 先区分控件与区域：图标按钮、工具栏等真实控件用 `button` / `v-btn`；卡片、列表项、封面等整块点击区域
  用容器 + `@click`，默认只做鼠标入口，不补键盘路径。需要键盘入口时在区域内放真实按钮/链接。详见
  [交互元素与点击区域规则](../../rules/interaction-rules.md)。

## 深浅主题

- 全局主题在 `src/assets/themes/default.scss`（`html.default`）与 `src/assets/themes/dark.scss`
  （`html.dark`）成对定义。组件 `<style scoped>` 内局部覆写深色样式时，在默认规则写浅色值，再通过
  `.dark .selector` 或 `html.dark .selector` 覆盖深色值，禁止只处理单一主题。
- 浅色背景体系偏暖白/浅灰（`#ffffffff`、`--box-bg-1: #f9f6f2ff`），深色背景体系偏 One Dark 冷灰蓝
  （`--app-page-bg: #1e1e1eff`、`--app-side-bg: #151c26ff`、`--box-bg-1: #21252bff`）；语义相反不要硬
  翻转色值。仅在现有变量无法满足需要时，参考 [references/tokens.md](references/tokens.md) 的中性灰阶做
  局部补充。
- 阴影与半透明边框：浅色下黑色半透明、深色下高透明白色对应 **`--common-shadow-1/2/4/8`**（`default.scss`
  为 `#000000xx`，`dark.scss` 为 `#ffffffxx`）；`--common-shadow-t-*` 语义相反（浅色白、深色黑），仅用于
  需要反相遮罩或深色下黑影的特定场景。

## 分享截图约束

- `TGShare.canvas`（`generateShareImg`）使用 `@btmuli/html2canvas` fork，不按上游 html2canvas 1.4.1
  的旧支持列表限制样式。以实际解析版本和对应的
  [CSS 支持与限制](https://github.com/BTMuli/html2canvas/blob/v1.1.0/docs/features.md)为准。
- 1.1.0 已支持 `color-mix()` 的 `srgb`、`srgb-linear`、`oklab` 双颜色混合（含嵌套、百分比、
  预乘 alpha），也支持 CSS Color 4 颜色。保留语义色变量和现有 SCSS 封装，例如
  `github-tag-dark-gen`；不要为了分享图把已支持的 `color-mix()` 固化为颜色字面量。
- 1.1.0 还支持有序 `filter` / `backdrop-filter`（含 WebKit 前缀）、`object-fit` / `object-position`、
  单行省略号、横排多行截断、表格共享边框、轮廓偏移、部分裁剪与单层渐变蒙版等。Canvas 重建并不等同
  于浏览器原生截图，复杂滤镜和变换组合仍需验证；SVG `url()` 滤镜、混合模式及多层蒙版等需核对实际
  版本支持，不能把开发分支能力直接当作发行版能力。
- 优先保留原界面样式；仅针对实际复现的分享渲染差异调整克隆节点或提供局部兼容样式，并检查浅色与深色。
- 获取分享 DOM 使用原生 `querySelector` 或 `useTemplateRef`。
- `TGShare.modern` 的文本换行约束见[modern-screenshot 分享换行规则](../../rules/modern-screenshot-rules.md)：
  分享根节点内本应单行的文本需显式 nowrap，依赖 `fit-content` 的换行标题只在克隆节点放宽宽度。

## 验证

- 按 [测试与交付检查规范](../testing/SKILL.md) 执行对应检查：样式改动运行 `pnpm lint:style`（或定向
  `pnpm exec stylelint <paths>`）；涉及 `.vue` 或 TypeScript 运行 `pnpm lint-vue` 与
  `pnpm exec eslint <paths>`。
- 仅在用户明确要求桌面截图识别时，才按 [tauri-connector 规范](../tauri-connector/SKILL.md) 连接 debug
  窗口（`--window-id TeyvatGuide`），分别截图检查浅色与深色主题；默认不主动启动桌面应用。
- 对照 [references/tokens.md](references/tokens.md) 的「自检清单」逐项核对：双主题覆盖、对比度、
  `--font-title` 字重、间距与圆角档位、8 位 hex 格式、语义 token 使用。
