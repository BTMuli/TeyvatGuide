# Tauri 权限配置

`windows/` 按窗口维护基础权限，`platforms/` 维护平台补充权限。文件名和 `identifier` 统一使用
kebab-case，并保持一致；`windows` 中的值仍使用实际窗口标签。

| 文件                                                             | 窗口标签                    | 平台                  | 用途                                   |
| ---------------------------------------------------------------- | --------------------------- | --------------------- | -------------------------------------- |
| [windows/main-window.json](windows/main-window.json)             | `TeyvatGuide`               | Windows、macOS、Linux | 主窗口基础权限                         |
| [windows/sub-window.json](windows/sub-window.json)               | `Sub_window`                | Windows、macOS、Linux | 帖子、公告等子窗口                     |
| [windows/dev-json-window.json](windows/dev-json-window.json)     | `Dev_JSON`                  | Windows、macOS、Linux | JSON 查看窗口                          |
| [windows/mhy-client-window.json](windows/mhy-client-window.json) | `mhy_client`                | Windows、macOS、Linux | 米游社客户端及其受信远程来源           |
| [platforms/main-desktop.json](platforms/main-desktop.json)       | `TeyvatGuide`               | Windows、macOS        | 窗口定位、文件访问、记录同步和凭据管理 |
| [platforms/main-windows.json](platforms/main-windows.json)       | `TeyvatGuide`               | Windows               | Yae DLL 资源读取                       |
| [platforms/clipboard-macos.json](platforms/clipboard-macos.json) | `TeyvatGuide`、`Sub_window` | macOS                 | 图片剪贴板写入                         |

所有 capability 都在 [tauri.conf.json](../tauri.conf.json) 的 `app.security.capabilities` 中显式启用，
由各文件的 `platforms` 限定生效平台。平台配置文件只维护其他平台差异，避免重复权限清单。

权限按插件和标识符分组排列，`default` 放在该插件的开头。`record-sync:default` 当前仍展开为
`record-sync:allow-publish`、`record-sync:allow-check-publish`、`record-sync:allow-pull`、
`record-sync:allow-test-connection`、`record-sync:allow-list-directories`、
`record-sync:allow-scan-directory`、`record-sync:allow-snapshot-summaries`、
`record-sync:allow-credential-status`、
`record-sync:allow-save-credential`、`record-sync:allow-forget-credential`、
`record-sync:allow-begin-credential-session` 和 `record-sync:allow-end-credential-session`；插件新增命令时必须重新审视默认授权是否仍合适。简单授权已由同文件
字符串形式的权限集覆盖时，无需重复列出；带 `allow` / `deny` 的对象负责范围约束，必须保留。修改权限集时
同时检查其展开后的命令和范围。

`snapshot-summaries` 只读取受控目录内的快照概要，不导入记录；沿用主窗口与 Windows/macOS
的授权范围，不向其他窗口或远程页面开放。

本地页面与远程页面的权限边界由 `windows`、`remote.urls` 和 `local` 共同决定。新增共享权限前，
应核对每个窗口及来源的实际需求。参见 [Tauri capability 文档](https://v2.tauri.app/security/capabilities/)。

JSON 的 `$schema` 指向 `../../gen/schemas/desktop-schema.json`，该文件由 Tauri 构建生成，不纳入版本控制。
