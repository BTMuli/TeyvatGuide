# TeyvatGuide 仓库说明

本文件对整个仓库生效。项目级代理资料集中在 `.agents/`。

## 开始工作

- 先阅读任务涉及的现有实现、`package.json` 与对应配置，不根据旧版本习惯猜测。
- 保留用户已有修改；不要覆盖、回退或顺带整理与任务无关的文件。
- 只在用户明确要求提交时执行 `git add` 或 `git commit`。

## 按任务加载规则

- TypeScript、Vue 或类型声明：读取 `.agents/rules/typescript-rules.md`；需要完整模式时使用
  `.agents/skills/typescript-standards/SKILL.md`。
- 网络请求层、接口响应校验或考虑对数据重新做 unknown 校验：读取
  [边界校验规则](.agents/rules/boundary-validation-rules.md)，遵守混合渐进策略，不重复校验
  内部强类型数据。
- Vue 组件、组合式 API 或 Vue 现代化改造：使用 `.agents/skills/vue3-standards/SKILL.md`。
- 界面设计、双主题语义 token、排版间距或圆角描边：使用 `.agents/skills/fluent2-design/SKILL.md`。
- 界面切换、路由过渡、Tab/浮层动效与无障碍降级：读取
  [界面切换与动效规则](.agents/rules/ui-motion-rules.md)。
- 界面布局、信息层级或用户可见文案：读取
  [界面信息与辅助文案规则](.agents/rules/ui-content-rules.md)。多行或多列布局统一使用 Flex，只有用户
  明确指定时才使用 Grid。避免不必要的辅助标签与说明，让布局本身发挥解释作用。
- 界面消息、确认或浮层：读取 [界面反馈与浮层规则](.agents/rules/ui-components-rules.md)；不使用
  `v-alert` / `v-dialog` / `v-snackbar`，消息统一 `showSnackbar`，浮层统一 `TopOverlay`。
- 控件、可点击卡片或整块点击区域：读取 [交互元素与点击区域规则](.agents/rules/interaction-rules.md)。
  控件用原生 `button`；整块卡片/列表行用容器 + `@click`，默认只做鼠标入口；需要键盘入口时在区域内放
  真实按钮/链接。
- SQLite：读取 `.agents/rules/sqlite-rules.md`。
- 跨语言源代码的文件头、函数、类型与 `@since`：读取
  [源代码版本与注释元数据规则](.agents/rules/source-metadata-rules.md)。
- Sentry 错误、事件、堆栈、版本回归或线上修复验证：使用
  `.agents/skills/sentry-mcp/SKILL.md`，默认只读查询；变更 issue 状态或项目配置前须取得明确授权。
- 项目结构、命令或跨前后端开发：使用 `.agents/skills/teyvat-guide/SKILL.md`。
- 分享截图或使用 `TGShare.modern` / modern-screenshot：读取
  [modern-screenshot 分享换行规则](.agents/rules/modern-screenshot-rules.md)，重点检查文本换行与冻结宽度。
- 交付验收或验证方式选择：使用 `.agents/skills/testing/SKILL.md`，按改动风险
  选择检查，不把 lint 通过当作功能验证完成。
- Tauri 桌面 UI：除非用户明确要求截图识别，否则不主动使用 connector 调试桥；
  需要调用时遵循 `.agents/skills/tauri-connector/SKILL.md`，并优先复用已在运行的 debug 实例。
- Git 提交、拆分规划、提交信息或就绪审查：使用 `.agents/skills/git-workflow/SKILL.md`，并遵循
  `.agents/rules/git-commit-rules.md`；只有明确要求创建提交才可暂存和提交。暂存区已有无关内容时按
  该规则的「隔离提交」执行（`git commit --only`），不要提交整份暂存区。

## 全仓库优化与保留边界

- **「我的角色」界面豁免**：`/user/characters`（`src/pages/User/Characters.vue`、`src/components/userAvatar/*`
  以及 `TuaDetailOverlay` 依赖 `TOverlay` 的既有进出场切换效果）为已定稿保留基准；进行全仓库级 UI 与切换效果
  优化时，必须保持该界面的 UI 与切换效果原样不动。
- **全仓库规范对齐**：除上述豁免范围外，开展全仓库优化任务时应按照 `.agents/rules/*` 与 `.agents/skills/*`
  统一对齐主题语义变量、Fluent 2 视觉规范、切换动效、交互语义、Vue 3 / TS 标准及已知可修复缺陷，
  不得因“历史遗留”借口保留明显不一致或有缺陷的实现。

## 分享截图

- 只有走 `generateShareImg`（html2canvas）的分享图，其样式才不得使用 `color-mix()`，也不得复用
  内部包含 `color-mix()` 的现有 SCSS 封装。`TGShare.modern` 可以处理 `color-mix()`，不必规避。
- 获取分享 DOM 时，只使用原生 `querySelector` 或 Vue 的 `useTemplateRef`；不得使用已过时的 `ref`
  绑定模板元素。
- 使用 `TGShare.modern` / modern-screenshot 时，分享根节点内本应单行的文本必须显式 nowrap；
  依赖 `fit-content` 的换行标题只在克隆节点放宽宽度。详见
  [modern-screenshot 分享换行规则](.agents/rules/modern-screenshot-rules.md)。

## 基本验证

- 界面设计、实现和验收默认以正常桌面窗口为准。仅在用户明确要求时考虑窄窗口适配与验证。
- 验证命令与适用范围统一维护在 `.agents/skills/testing/SKILL.md`，按改动选择最小充分检查。
- `pnpm lint` 不包含类型检查或 Rust 检查，不能作为全部验证通过的依据；仓库当前未配置自动化测试。
- 纯文档改动检查内容、链接、格式和技能有效性，不默认构建或启动应用。
- 报告实际运行的命令、结果，以及未验证项和原因；交付或验收不等于提交授权。

## Luna-first Engineering Rules

Use GPT-5.6 Luna Max as the primary model for normal coding, analysis, testing, review, and task orchestration. Sol is
an on-demand advisor, not the default supervisor.

### Automatic routing

Before substantial work, silently choose the cheapest route that preserves quality:

1. `LUNA_LOCAL`: Luna handles the task in the primary thread when requirements are clear or delegation overhead
   would exceed the work.
2. `LUNA_PARALLEL`: Luna delegates at least two genuinely independent packets to `luna_worker` when parallelism
   materially improves speed or protects the main context.
3. `SOL_ADVISED`: Luna delegates one explicit hard decision to `sol_advisor`, receives a plan or ruling, then returns
   implementation to Luna.

Do not call Sol merely because a task is long or touches many files. Size creates Luna packets; uncertainty, risk,
and reasoning difficulty justify Sol.

### Sol escalation gate

Call `sol_advisor` only when at least one condition holds:

- requirements remain materially ambiguous or contradictory after targeted inspection;
- architecture, security, privacy, authentication, authorization, cryptography, payments, destructive migration,
  data integrity, distributed consistency, or breaking compatibility requires a decision;
- several plausible root causes remain after the cheapest discriminating checks;
- two evidence-based implementation attempts failed;
- final validation exposes an unresolved risk whose plausible failure cost is high.

Before calling Sol, provide:

- one decision question;
- relevant evidence already collected;
- constraints and non-negotiables;
- options considered, if known;
- the required return format: recommendation, rationale, risks, implementation constraints, and acceptance criteria.

Sol does not perform routine implementation. After its decision, Luna executes and validates the plan. Request Sol
review at the end only when the final artifact still contains a high-risk judgment.

### Luna parallelism

Use `luna_worker` aggressively for independent implementation, tests, exploration, documentation, and mechanical
changes. Parallelize only when:

- packets do not depend on each other's unfinished output;
- every packet has explicit scope and acceptance criteria;
- writable files are disjoint;
- one owner is assigned per writable file;
- the primary Luna thread can integrate and validate the results.

Do not spawn agents for trivial tasks. More agents consume more tokens and can increase coordination cost.

### Task packet

Every delegated packet must include objective, context, in-scope and out-of-scope files, constraints, acceptance
criteria, exact validation, expected return, and escalation conditions.

Workers must stop on ambiguity, unexpected interface/dependency changes, security or data-integrity impact,
unavailable validation, material scope expansion, or two failed attempts.

### Acceptance

The primary Luna thread owns integration and normal final acceptance. Inspect actual diffs and validation results; do
not accept summaries alone. Sol owns only the difficult decision it was asked to make and any explicitly requested
high-risk final review.

Never claim a model ran unless the agent activity or tool result identifies it. If a configured model is unavailable,
report the limitation and use the best available safe route.
