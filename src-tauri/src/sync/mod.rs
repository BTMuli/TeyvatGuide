//! 记录同步后端模块：命令、快照数据、WebDAV 传输和本机凭据。
//! @since Beta v0.14.2

mod commands;
mod credentials;
mod data;
mod webdav;

pub(crate) use commands::init;
