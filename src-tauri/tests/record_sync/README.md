# 记录同步测试

此目录集中保存记录同步的 Rust 单元回归与显式 WebDAV 验收代码，不引入额外测试框架。

同步协议固定使用完整 v3：快照外层 `version` 与清单 `format_version` 均为数值 `3`，独立于应用版本和 SQLite schema。版本 1、2、未来值或无效的 current、历史清单和快照都必须拒绝；测试不得把旧 wire 版本当作兼容输入。

- `data.rs`：快照校验、兼容、补缺、冲突采用及事务。
- `webdav.rs`：传输、版本、标准条件发布、兼容模式追加、历史恢复和测试服务器。
- `weak_etag.rs`：弱 ETag 语法和兼容模式写入文件名的限制。
- `commands.rs`：IPC 参数、平台与主窗口合同。
- `credentials.rs`：凭据保存/复用前的协议授权和身份绑定边界。
- `credentials_session.rs`：仅用内存数据验证凭据会话的失效与替换。
- `e2e.rs`：需要显式配置的隔离数据库与 WebDAV 验收，默认忽略。

这些文件由 `src/sync/{commands.rs,data.rs,webdav.rs,webdav/transport.rs}` 和 `src/sync/credentials/{mod.rs,read_session.rs,macos.rs,windows.rs}` 的 `#[cfg(test)]` 路径声明挂载，仍是原模块的子模块，保留私有实现访问与测试用例名称，完整模块路径随归并调整；不是新建独立集成测试 crate，也不把内部实现改成公开 API。测试专用的下载包装器位于 `webdav.rs`，生产构建不包含它。独立 WebDAV 验收只发布并读取固定 v3，不按记录内容选择版本，也不自动改写或清理旧目录。

在 `src-tauri` 中运行现有库测试：

```sh
cargo test --locked --lib
```

真实 WebDAV 验收不会由上述命令自动执行。运行前需按 `e2e.rs` 的隔离要求准备独立源库副本、私有工作目录与专用 WebDAV 配置，不能指向应用正在使用的数据库或生产同步目录。

凭据边界测试默认不访问系统凭据库。`system_vault_password_lifecycle` 默认忽略，需要在已登录的交互式 Windows/macOS 用户会话中显式执行：

```sh
cargo test --locked --lib sync::credentials::tests::system_vault_password_lifecycle -- --ignored --exact --test-threads=1
```

此用例为每次运行生成独立应用命名空间，只操作合成凭据并在退出时清理；验证系统凭据 API 往返、身份绑定、长度极值、命名空间隔离、忘记和重复保存。Windows 网络登录会话没有用户凭据库，不能用 SSH 网络进程代替交互式会话；macOS 需在目标签名和系统授权条件下实测。该用例不替代实际应用界面、进程/系统重启和双向同步验收。既有 `real_database_webdav_roundtrip` 仍默认 ignored。
