# 记录同步测试

此目录集中保存记录同步的 Rust 单元回归与显式 WebDAV 验收代码，不引入额外测试框架。

同步协议固定使用完整 v3：快照外层 `version` 与清单 `format_version` 均为数值 `3`，独立于应用版本和 SQLite schema。版本 1、2、未来值或无效的 current、历史清单和快照都必须拒绝；测试不得把旧 wire 版本当作兼容输入。

- `data.rs`：快照校验、兼容、补缺、冲突采用及事务。
- `webdav.rs`：传输、版本、条件发布、历史恢复和测试服务器。
- `commands.rs`：IPC 参数、平台与主窗口合同。
- `credentials.rs`：凭据保存/复用前的协议授权和身份绑定边界。
- `e2e.rs`：需要显式配置的隔离数据库与 WebDAV 验收，默认忽略。

这些文件由 `src/sync/{commands.rs,data.rs,webdav.rs}` 和 `src/sync/credentials/mod.rs` 的 `#[cfg(test)]` 路径声明挂载，仍是原模块的子模块，保留私有实现访问与测试用例名称，完整模块路径随归并调整；不是新建独立集成测试 crate，也不把内部实现改成公开 API。测试专用的下载包装器位于 `webdav.rs`，生产构建不包含它。独立 WebDAV 验收只发布并读取固定 v3，不按记录内容选择版本，也不自动改写或清理旧目录。

在 `src-tauri` 中运行现有库测试：

```sh
cargo test --locked --lib
```

真实 WebDAV 验收不会由上述命令自动执行。运行前需按 `e2e.rs` 的隔离要求准备独立源库副本、私有工作目录与专用 WebDAV 配置，不能指向应用正在使用的数据库或生产同步目录。

此目录的凭据测试在接触硬件前验证拒绝分支，不替代实体 TPM / Secure Enclave 的保存、重启、复用和忘记验收。Windows 的专用密钥按系统用户固定，不能仅靠临时凭据文件路径隔离真实硬件生命周期测试。
