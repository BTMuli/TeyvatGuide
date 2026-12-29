# TeyvatGuide 设计 Token 与 Fluent 2 对照参考

本文件以仓库实际定义的全局 CSS 变量与 SCSS 工具为准（`src/assets/index.scss`、
`src/assets/themes/default.scss`、`src/assets/themes/dark.scss`、`src/assets/styles/utils.scss`），并
补充 Fluent 2（`@fluentui/tokens` / `fluent2.microsoft.design`）的概念映射与中性灰阶兜底参考。

> **Stylelint 约束**：`.stylelintrc.yml` 强制 `color-hex-length: long` 与 `color/format: hexa`。在
> `.vue` / `.scss` 源码中直接书写 hex 颜色时，必须写满 **8 位 RGBA**（如 `#f5f5f5ff`、`#0000001a`）。

## 1. 仓库现有全局语义变量（优先复用）

### 主题双态变量（`themes/default.scss` 与 `themes/dark.scss`）

| 变量名                | 浅色值（`html.default`） | 深色值（`html.dark`） | 典型用途                           |
| --------------------- | ------------------------ | --------------------- | ---------------------------------- |
| `--app-page-bg`       | `#ffffffff`              | `#1e1e1eff`           | 页面主画布、浮层面板底色           |
| `--app-page-content`  | `#2f2f2fff`              | `#d0d0d0ff`           | 页面默认正文前景                   |
| `--app-side-bg`       | `#f2f2f2ff`              | `#151c26ff`           | 侧边栏、子菜单容器背景             |
| `--app-side-content`  | `#222222ff`              | `#ddddddff`           | 侧边栏前景文字与图标               |
| `--app-scroll-bg`     | `var(--tgc-yellow-3)`    | `var(--tgc-od-white)` | 滚动条滑块颜色                     |
| `--box-bg-1`          | `#f9f6f2ff`              | `#21252bff`           | 卡片、面板、列表项默认底色         |
| `--box-bg-2`          | `#f2f9f6ff`              | `#323844ff`           | 选中态、内嵌区块、次级高亮底色     |
| `--box-bg-3`          | `#dee4e9ff`              | `#282c34ff`           | 悬停底色、禁用底色、内嵌说明区     |
| `--box-bg-4`          | `#f5f5f5ff`              | `#3d424bff`           | 列表/卡片悬停与次级浮起底色        |
| `--box-bg-blue`       | `#249ffdff`              | `var(--tgc-blue-1)`   | 蓝色功能底色                       |
| `--box-bg-t-1`        | `var(--tgc-dark-5)`      | `var(--tgc-white-3)`  | 反色容器背景                       |
| `--common-text-title` | `var(--tgc-dark-8)`      | `var(--tgc-yellow-2)` | 标题、关键数值、强强调前景         |
| `--box-text-1`        | `var(--tgc-dark-5)`      | `var(--tgc-white-1)`  | 卡片主文本                         |
| `--box-text-2`        | `var(--tgc-dark-2)`      | `var(--tgc-white-2)`  | 卡片次级文本                       |
| `--box-text-3`        | `var(--tgc-blue-2)`      | `var(--tgc-blue-1)`   | 蓝色文本/链接                      |
| `--box-text-4`        | `var(--tgc-blue-3)`      | `var(--tgc-white-4)`  | 副标题、说明标签、弱化元信息       |
| `--box-text-5`        | `var(--tgc-pink-1)`      | `var(--tgc-red-1)`    | 粉/红色标签                        |
| `--box-text-7`        | `var(--tgc-dark-7)`      | `var(--tgc-white-5)`  | 引用、统计计数次级前景             |
| `--box-text-8`        | `var(--tgc-od-orange)`   | `var(--tgc-yellow-1)` | 警示/重点提示前景                  |
| `--btn-text`          | `var(--tgc-yellow-2)`    | `var(--tgc-yellow-1)` | 配合 `--tgc-btn-1` 的按钮文字      |
| `--common-shadow-1`   | `#0000001a`              | `#ffffff1a`           | 默认 1px 细边框、弱悬停/投影       |
| `--common-shadow-2`   | `#00000033`              | `#ffffff33`           | 强调边框、悬停边界、常规投影       |
| `--common-shadow-4`   | `#00000066`              | `#ffffff66`           | 较深半透明边界与投影               |
| `--common-shadow-8`   | `#000000cc`              | `#ffffffcc`           | 高对比半透明遮罩/边框              |
| `--common-shadow-t-1` | `#ffffff1a`              | `#0000001a`           | 反相极弱阴影（浅白深黑）           |
| `--common-shadow-t-2` | `#ffffff33`              | `#00000033`           | 反相阴影（浅白深黑，用于部分浮层） |
| `--common-shadow-t-4` | `#ffffff66`              | `#00000066`           | 反相中度阴影（浅白深黑）           |
| `--common-shadow-t-8` | `#ffffffcc`              | `#000000cc`           | 反相深阴影（浅白深黑）             |
| `--dialog-header-bg`  | `#f6efe7ff`              | `#2f2e30ff`           | `TOverlayPanel` 头部背景           |
| `--dialog-footer-bg`  | `#f9f6f2ff`              | `#21252bff`           | `TOverlayPanel` 底部/分享区背景    |
| `--icon-filter`       | `brightness(0.35)`       | `none`                | 浅色下压暗白底图标的滤镜           |
| `--gs-filter`         | `brightness(0.75)`       | `none`                | 浅色下调整图标明度的滤镜           |

> **勿用未定义变量**：历史个别文件中出现过 `--common-text-sub`，但该变量从未在 `themes/*.scss` 中定义，
> 新增代码禁止使用；次级说明文字请使用 `--box-text-4`、`--box-text-2` 或 `--app-page-content`。

### 全局固定色板、按钮与字体（`src/assets/index.scss`）

- **按钮底色**：`--tgc-btn-1: var(--tgc-dark-7)`（`#393b40ff`），常与 `--btn-text` 成对用于主操作按钮。
- **原神主题黄**：`--tgc-yellow-1`（`#ffcd0cff`）、`--tgc-yellow-2`（`#f4d8a8ff`）、`--tgc-yellow-3`（`#e0c06bff`）。
- **One Dark 状态与强调色**（组件内语义强调首选）：
  - `--tgc-od-orange`: `#d19a66ff`（警告、重点开关、焦点高亮）
  - `--tgc-od-red`: `#e06c75ff`（错误、删除、危险操作）
  - `--tgc-od-blue`: `#61afefff`（信息、勾选、焦点环）
  - `--tgc-od-green`: `#98c379ff`（成功、完成状态）
  - `--tgc-od-purple`: `#c678ddff`
  - `--tgc-od-white`: `#abb2bfff`
- **基础中性与平台色**：`--tgc-white-1..5`、`--tgc-dark-1/2/5/7/8`、`--tgc-blue-1..3`、`--tgc-pink-1`、`--tgc-red-1`。
- **字体**：
  - `--font-text`: `"JetBrians mono", "Genshin-Light", sans-serif`（正文、控件、按钮）
  - `--font-title`: `"JetBrians mono Bold", "Genshin", serif`（标题专用，**必须配 `font-weight: normal`**）
- **Z-index**：`--tgi-top: 10`、`--tgi-dialog: 100`、`--tgi-geetest: 100`、`--tgi-loading: 100`、`--tgi-hyperlink: 100`、`--tgi-snackbar: 9999`。
- **动效 Token**（详见[界面切换与动效规则](../../../rules/ui-motion-rules.md)）：
  `--motion-duration-fast`（`140ms`）、`--motion-duration-normal`（`220ms`）、
  `--motion-duration-slow`（`320ms`）、`--motion-ease-standard`（`cubic-bezier(0.33, 0, 0.67, 1)`）、
  `--motion-ease-decelerate`（`cubic-bezier(0.1, 0.9, 0.2, 1)`）、
  `--motion-ease-accelerate`（`cubic-bezier(0.7, 0, 1, 0.5)`）。

## 2. 仓库排版、间距、圆角与 Fluent 2 对应

### 排版层级

| 角色          | 字体变量                        | 字重                                                 | 仓库常用字号 / 行高               |
| ------------- | ------------------------------- | ---------------------------------------------------- | --------------------------------- |
| 微角标/脚标   | `--font-text`                   | `400` / `600`                                        | `10px / 14px`                     |
| 次级/元信息   | `--font-text`                   | `400`                                                | `12px / 16px`（或 `18px`）        |
| 辅助说明      | `--font-text`                   | `400`                                                | `13px / 20px`                     |
| 正文/按钮     | `--font-text`                   | `400` / `500` / `600`                                | `14px / 20px`                     |
| 卡片/二级标题 | `--font-title` 或 `--font-text` | `--font-title` 用 `normal`；`--font-text` 可用 `600` | `16px / 22px`                     |
| 面板/顶栏标题 | `--font-title`                  | `normal`（必须）                                     | `18px / 24px` 或 `20px / 26–28px` |
| 大型页头      | `--font-title`                  | `normal`（必须）                                     | `24–28px / 32–36px`               |

### 间距（4px 基准）

- 仓库主流紧凑档位：`4px`（微元素/图标文间）、`8px`（常规控件与列表项间距/内边距）、`12px`（分组与卡片
  内边距）、`16px`（大卡片与浮层面板内边距）、`24px`（大页头或空状态区）。
- `2px` / `6px` 仅用于紧凑图标或行内标签微调对齐。

### 圆角与描边

| 档位    | 值     | 仓库常见适用对象                             |
| ------- | ------ | -------------------------------------------- |
| None    | `0`    | 贴边栏、分栏/切换按钮组内侧相邻边            |
| Small   | `2px`  | 迷你状态徽章、列表项内小图                   |
| Medium  | `4px`  | 按钮、输入框、下拉框、列表项、小标签（主力） |
| Large   | `8px`  | 卡片、工具栏区块、大内容容器                 |
| X-Large | `12px` | `TopOverlay` 面板、弹出菜单、popover         |
| Circle  | `50%`  | 头像、圆形图标按钮                           |

- 默认描边：`1px solid var(--common-shadow-1)`；强调/悬停描边：`1px solid var(--common-shadow-2)`；
  空状态虚线框：`1px dashed var(--common-shadow-1)`。

## 3. Fluent 2 中性灰阶兜底参考（仅局部无合适变量时使用）

当局部组件确实无法用 `--app-*` / `--box-*` / `--common-shadow-*` 表达阶梯关系时，可参考 Fluent 2 官方
`@fluentui/tokens` 的中性灰阶定义组件局部 CSS 变量，并**补全 `ff` 写成 8 位 hex**，同时给出浅色与深色
双映射：

| Fluent 语义                    | Light（8 位 hex） | Dark（8 位 hex） |
| ------------------------------ | ----------------- | ---------------- |
| colorNeutralBackground1        | `#ffffffff`       | `#292929ff`      |
| colorNeutralBackground2        | `#fafafaff`       | `#1f1f1fff`      |
| colorNeutralBackground3        | `#f5f5f5ff`       | `#141414ff`      |
| colorSubtleBackgroundHover     | `#f5f5f5ff`       | `#383838ff`      |
| colorSubtleBackgroundPressed   | `#e0e0e0ff`       | `#2e2e2eff`      |
| colorSubtleBackgroundSelected  | `#ebebebff`       | `#333333ff`      |
| colorNeutralForeground1        | `#242424ff`       | `#ffffffff`      |
| colorNeutralForeground2        | `#424242ff`       | `#d6d6d6ff`      |
| colorNeutralForeground3        | `#616161ff`       | `#adadadff`      |
| colorNeutralForegroundDisabled | `#bdbdbdff`       | `#5c5c5cff`      |
| colorNeutralStroke1            | `#d1d1d1ff`       | `#666666ff`      |
| colorNeutralStroke2            | `#e0e0e0ff`       | `#525252ff`      |
| colorNeutralStroke3            | `#f0f0f0ff`       | `#3d3d3dff`      |

## 4. 自检清单

- 优先复用现有语义变量（`--app-*`、`--box-*`、`--common-*`、`--tgc-*`、`--btn-text`），未使用未定义的
  `--common-text-sub` 与 `--common-shadow-6`。
- 新增局部或全局颜色同时验证浅色（`html.default`）与深色（`.dark` / `html.dark`），无裸 3/6 位 hex。
- 正文对比度 ≥ 4.5:1，大号文本 ≥ 3:1。
- 所有 `font-family: var(--font-title)` 均声明 `font-weight: normal`。
- 间距尽量为 4 的倍数（以 `4/8/12/16px` 为主）；圆角收敛于 `0/2/4/8/12/50%` 档位，普通按钮不胶囊化。
- hover / active / selected / `:focus-visible` 状态均有清晰可辨的背景、描边或焦点环。
- 切换与动效使用 `--motion-*` token、只动画合成属性并提供 `@media (prefers-reduced-motion: reduce)` 降级。
- 反馈、浮层、动效与点击区域符合 `ui-components-rules.md`、`ui-motion-rules.md`、`interaction-rules.md` 与 `ui-content-rules.md`。
- `TGShare.canvas` 基于 `@btmuli/html2canvas` 1.1.0 或更高版本时，可保留受支持的 `color-mix()` 及原有
  SCSS 颜色封装；按实际依赖版本核对能力。`TGShare.modern` 遵循 `modern-screenshot-rules.md`。
