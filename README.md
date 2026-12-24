---
Author: 目棃
Description: 说明文档
Date: 2023-03-05
Update: 2026-12-24
---

> 本文档 [`Frontmatter`](https://github.com/BTMuli/MuCli#Frontmatter) 由 [MuCli](https://github.com/BTMuli/Mucli) 自动生成于 `2023-03-05 14:41:55`
>
> 更新于 `2026-12-24 16:31:01`

[![Ask DeepWiki](https://deepwiki.com/badge.svg)](https://deepwiki.com/BTMuli/TeyvatGuide) [![FOSSA Status](https://app.fossa.com/api/projects/git%2Bgithub.com%2FBTMuli%2FTeyvatGuide.svg?type=shield)](https://app.fossa.com/projects/git%2Bgithub.com%2FBTMuli%2FTeyvatGuide?ref=badge_shield)

[![](https://img.shields.io/github/last-commit/BTMuli/TeyvatGuide)](https://github.com/BTMuli/TeyvatGuide/commits) [![](https://img.shields.io/github/commits-since/BTMuli/TeyvatGuide/latest?include_prereleases)](https://github.com/BTMuli/TeyvatGuide/commits)

[![](https://img.shields.io/badge/UIAF-v1.1-orange?style=for-the-badge)](./docs/standards/UIAF.md) [![](https://img.shields.io/badge/UIGF-v3.0-red?style=for-the-badge)](./docs/standards/UIGF3.md) [![](https://img.shields.io/badge/UIGF-v4.2-red?style=for-the-badge)](./docs/standards/UIGF.md)

[![](https://img.shields.io/github/license/BTMuli/TeyvatGuide?style=for-the-badge)](./LICENSE)

<div style="width: 100%; text-align: center; margin: 0 auto;">
  <img alt="icon" src="https://s2.loli.net/2023/10/19/Y5DpBQRy3usLHEb.png" />
</div>

# Teyvat Guide

基于 Tauri 2 的原神工具应用，支持 Windows 和 macOS 平台。

Game tool for Genshin Impact players, built with Tauri 2 and supporting Windows and macOS.

## 下载 / Download

> Windows 版本已经通过微软商店审核，可以直接在商店下载。

<a href="https://apps.microsoft.com/store/detail/9NLBNNNBNSJN?launch=true&cid=BTMuli&mode=mini">
	<img src="https://get.microsoft.com/images/zh-cn%20dark.svg" alt="download"/>
</a>

> macOS 用户可以通过 Github Release 下载，可能需要[额外操作](docs/macos-gatekeeper/README.md)以打开。

> macOS users could download the app from GitHub release, [extra steps](docs/macos-gatekeeper/README-EN.md) are needed to open the app.

[![GitHub release (latest by date)](https://img.shields.io/github/v/release/BTMuli/TeyvatGuide?style=for-the-badge)](https://github.com/BTMuli/TeyvatGuide/releases/latest)

## 仓库概况 / Repo Stats

![Status](https://repobeats.axiom.co/api/embed/345d4bae5dc7e5184af4452b9dad01a671e220b3.svg "Repobeats analytics image")

## 功能 / Features

- 免登陆功能：
  - [x] 限时祈愿、近期活动、素材日历及养成目标
  - [x] 限时祈愿卡池与 UP 物品详情查看、分享
  - [x] 游戏内公告&活动获取
  - [x] 米游社官方帖获取（支持通过 ID 获取）
  - [x] 米游社各分区帖子获取（支持通过 ID 获取）
  - [x] 米游社话题帖子获取（通过话题点击跳转）
  - [x] 他人主页信息获取
  - [x] 他人合集信息获取
  - [x] 成就管理（UIAF v1.1），支持 [`Yae`](https://github.com/HolographicHat/Yae) 导入 & 自动导入（内置Yae）
  - [x] 游戏安装管理
  - [x] 祈愿管理（UIGF v3.0，UIGF v4.2）
  - [x] 背包物品获取，包括材料&武器&圣遗物（内置 Yae）
  - [x] 留影叙佳期画片查看
  - [x] 帖子收藏
  - [x] 帖子评论查看&分享
  - [x] 同人图/COS榜单查看
  - [x] 七圣召唤卡牌图鉴

- 登陆功能：

  > 支持 扫码/验证码/Cookie 登陆，支持多账号管理
  - [x] 首页组件：限时祈愿、近期活动、游戏签到、实时便笺
  - [x] 养成计划与材料缺口统计
  - [x] 原神战绩
  - [x] 角色详情
  - [x] 高难挑战与统计（深境螺旋/真境剧诗/幽境危战）
  - [x] 祈愿数据获取（近一年）
  - [x] 千星奇域颂愿数据获取（近一年）
  - [x] 用户主页，支持发帖/回复
  - [x] 一键完成米游币每日任务&游戏签到
  - [x] 游戏兑换码兑换，支持一键兑换
  - [x] 兑换中心，支持米游币兑换虚拟商品

- Wiki 功能：
  - [x] 角色图鉴（支持名称搜索）
  - [x] 武器图鉴（支持名称搜索、等级属性预览）
  - [x] 名片图鉴
  - [x] 材料图鉴（支持分类筛选、排序和过滤）
  - [x] 圣遗物套装图鉴
  - [x] 食物和书籍数据查看

- 应用功能：
  - [x] 浅色/深色主题切换
  - [x] 系统代理配置（支持商店版回环限制处理）
  - [x] 数据备份、恢复与缓存管理
  - [x] [通过 WebDAV 在 Windows/macOS 设备间手动同步原神祈愿与高难挑战记录](docs/windows-macos-sync.md)
  - [x] 隐藏 UID（仅界面、分享图与导出文件名；日志与数据文件不受影响）
  - [x] 米游社 JSBridge
  - [x] [终端命令行调用](#命令行执行实用脚本)
  - [x] 支持胡桃云

### 命令行执行实用脚本

先完全退出 TeyvatGuide（包括托盘中的实例），再用 `us` 子命令启动应用。以下命令会为应用内所有账号执行实用脚本，执行结束后退出。

```powershell
.\TeyvatGuide.exe us --exit
```

在 Windows 任务计划程序中，将 `TeyvatGuide.exe` 的完整路径填入「程序或脚本」，将 `us --exit` 填入「添加参数」。

- `--uids`（`-u`）指定一个米游社 UID。指定多个账号时为每个 UID 重复写一次，例如 `us --uids 123456789 --uids 987654321 --exit`。省略 `--uids` 时执行所有账号。
- `--exit`（`-e`）在脚本执行结束后退出应用。
- `--skip`（`-s`）在触发极验时跳过验证，并将该次签到标记为失败。

## 贡献者 / Contributors

[Contributors](https://github.com/BTMuli/TeyvatGuide/graphs/contributors)

## UI 参考 / UI Reference

- ~~[Snap.Hutao](https://github.com/DGP-Studio/Snap.Hutao)~~
- [Starward](https://github.com/Scighost/Starward)
- [米游社](https://www.miyoushe.com/ys/)
- [原神](https://yuanshen.com/)

## 相关文档 / Docs

- Changelog: [CHANGELOG](docs/changelogs/CHANGELOG-v0.13.x.md)
- 资源来源：[项目资源说明](docs/项目资源说明.md)
- UIAF：[UIAF v1.1](docs/standards/UIAF.md)
- UIGF：[UIGF v3.0](docs/standards/UIGF3.md)，[UIGF v4.2](docs/standards/UIGF.md)
- [macOS 平台门禁属性导致应用无法打开应用的修复指引](docs/macos-gatekeeper/README.md)
- [如何导入胡桃数据库](https://app.btmuli.ink/docs/TeyvatGuide/import-hutao-db.html)

## 特定项目 / Special Project

- [@btmuli/html2canvas](https://github.com/BTMuli/html2canvas)：用于分享图生成的 html2canvas fork。
- [MuCli](https://github.com/BTMuli/MuCli)：基于 NodeJS 的命令行工具，用于生成项目文档。
- [TGAssistant](https://github.com/BTMuli/TGAssistant)：Teyvat Guide 的资源获取、解析、处理仓库。
- [WhiteTea](https://github.com/BTMuli/WhiteTea)：Github Bot，（半）自动化处理 Teyvat Guide 的 Issue 和 Pull Request。

## 技术栈 / Tech Stack

- [Tauri](https://github.com/tauri-apps/tauri)
- [Vue3](https://github.com/vuejs/core)
- [TypeScript](https://github.com/microsoft/TypeScript)
- [Vite](https://github.com/vitejs/vite)
- [Vuetify](https://github.com/vuetifyjs/vuetify)
- [Pinia](https://github.com/vuejs/pinia)
- [SQLite](https://www.sqlite.org/)
- [Rust](https://www.rust-lang.org/)

## 第三方组件 / Plugins

- [Ajv](https://github.com/ajv-validator/ajv/)：用于校验UIAF&UIGF导入数据
- [Artplayer](https://artplayer.org/)：用于米游社帖子视频播放解析
- [Echarts](https://echarts.apache.org/zh/index.html)：用于祈愿概览图生成
- [Sentry](https://github.com/getsentry/sentry)：用于收集应用崩溃信息
- [Snap.HPatch](https://github.com/DGP-Studio/Snap.HPatch)：用于解析游戏资源

## 协议 / License

项目基于 [MIT](LICENSE) 协议开源。

应用版本号遵循 [Semantic Versioning 2.0.0](https://semver.org/lang/zh-CN/) 规范。

隐私政策：[Privacy](https://app.btmuli.ink/docs/TeyvatGuide/privacy.html)

[![FOSSA Status](https://app.fossa.com/api/projects/git%2Bgithub.com%2FBTMuli%2FTeyvatGuide.svg?type=large)](https://app.fossa.com/projects/git%2Bgithub.com%2FBTMuli%2FTeyvatGuide?ref=badge_large)

## 鸣谢 / Thanks

本项目在开发过程中参考了诸多相关开源项目，特此鸣谢。

- [UIGF Organization](https://github.com/UIGF-org)
- ~~[Snap.Hutao](https://github.com/DGP-Studio/Snap.Hutao)~~
- [Starward](https://github.com/Scighost/Starward)
- [xunkong](https://github.com/xunkong/xunkong)
- [gs-helper](https://github.com/vikiboss/gs-helper)
- [paimon-moe](https://github.com/MadeBaruna/paimon-moe)
- [Adachi-BOT](https://github.com/Arondight/Adachi-BOT)
- [amos-data](https://github.com/yuehaiteam/amos-data)
- [MihoyoBBSTools](https://github.com/Womsxd/MihoyoBBSTools)
- [nonebot-plugin-mystool](https://github.com/Ljzd-PRO/nonebot-plugin-mystool)
- [Yae](https://github.com/HolographicHat/Yae)
- [MiyoQian](https://github.com/Marchen-orz/MiyoQian)
- [genshin-travelers-tales](https://www.bilibili.com/toy/genshin-travelers-tales)

[![Star History Chart](https://star-history.dera.page/svg?repos=BTMuli/TeyvatGuide&type=Timeline)](https://star-history.dera.page/#BTMuli/TeyvatGuide&Timeline)
