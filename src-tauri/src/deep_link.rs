//! Windows 普通权限协议进程向同一用户的管理员实例传递单个链接。
//! @since Beta v0.14.4

use crate::hutao;
use std::io::{self, Error, ErrorKind};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;
use std::time::Duration;
use tauri::{AppHandle, Emitter, async_runtime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use tokio::time::{sleep, timeout};
use widestring::{U16CStr, U16CString};
use windows_sys::Win32::Foundation::{ERROR_PIPE_BUSY, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
  ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
  SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
  GetTokenInformation, OWNER_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES,
  SECURITY_MAX_SID_SIZE, TOKEN_QUERY, TOKEN_USER, TokenSessionId, TokenUser,
};
use windows_sys::Win32::System::Pipes::{
  GetNamedPipeClientSessionId, GetNamedPipeServerProcessId, GetNamedPipeServerSessionId,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

const LIMIT: usize = 4096;
const TIMEOUT: Duration = Duration::from_secs(2);

/// 限制跨权限入口，内部路由事件和 CLI 参数不能经此通道投递。
/// @since Beta v0.14.4
fn supported(raw: &str) -> bool {
  if raw.len() > LIMIT || raw.contains(['#', '\0', '\r', '\n']) {
    return false;
  }
  let path = raw.split_once('?').map_or(raw, |(path, _)| path);
  hutao::login::callback_query(raw).is_some()
    || path == "teyvatguide://"
    || matches!(
      path.strip_suffix('/').unwrap_or(path),
      "teyvatguide://import_uigf" | "teyvatguide://import_uiaf"
    )
}

/// 将有效的 Windows SID 转为 SDDL 字符串并释放系统分配的内存。
/// @since Beta v0.14.4
unsafe fn sid_string(sid: PSID) -> io::Result<String> {
  let mut text = null_mut();
  if sid.is_null() || unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
    return Err(Error::last_os_error());
  }
  // SAFETY: 转换成功后系统返回以 NUL 结尾的字符串，复制后由 LocalFree 释放。
  let value = unsafe { U16CStr::from_ptr_str(text) }.to_string_lossy();
  unsafe { LocalFree(text.cast()) };
  Ok(value)
}

/// 以进程令牌中的用户和会话区分通道，普通令牌与同用户的提升令牌共用地址。
/// @since Beta v0.14.4
fn identity() -> io::Result<(String, u32)> {
  let mut token = null_mut();
  // SAFETY: 只查询当前进程令牌，成功后立即交给 OwnedHandle 管理。
  if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
    return Err(Error::last_os_error());
  }
  let token = unsafe { OwnedHandle::from_raw_handle(token) };
  let mut session = 0u32;
  let mut len = 0;
  // 用指针宽度对齐缓冲区，容纳 TOKEN_USER 和其后跟随的完整 SID。
  const SIZE: usize = size_of::<TOKEN_USER>() + SECURITY_MAX_SID_SIZE as usize;
  let mut user = [0usize; SIZE.div_ceil(size_of::<usize>())];
  // SAFETY: 两个缓冲区在调用期间有效，SID 在 user 被释放前完成复制。
  unsafe {
    if GetTokenInformation(
      token.as_raw_handle(),
      TokenSessionId,
      (&raw mut session).cast(),
      size_of::<u32>() as u32,
      &mut len,
    ) == 0
      || GetTokenInformation(
        token.as_raw_handle(),
        TokenUser,
        user.as_mut_ptr().cast(),
        SIZE as u32,
        &mut len,
      ) == 0
    {
      return Err(Error::last_os_error());
    }
    Ok((sid_string((*user.as_ptr().cast::<TOKEN_USER>()).User.Sid)?, session))
  }
}

/// v1 帧为大端 u16 字节数和单个 UTF-8 URL，接收端返回一个确认字节。
/// @since Beta v0.14.4
fn pipe_name(sid: &str, session: u32) -> String {
  format!(r"\\.\pipe\TeyvatGuide.deep-link.v1.{session}.{sid}")
}

/// 只允许当前用户连接本机管道；显式指定所有者，供客户端在发送链接前核对。
/// @since Beta v0.14.4
fn create_server(sid: &str, session: u32) -> io::Result<NamedPipeServer> {
  let sddl = U16CString::from_str(format!("O:{sid}D:P(A;;GA;;;{sid})"))
    .map_err(|_| ErrorKind::InvalidInput)?;
  let mut attrs =
    SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, ..Default::default() };
  // SAFETY: 描述符在管道创建期间有效，之后无论创建结果如何都由 LocalFree 释放。
  unsafe {
    if ConvertStringSecurityDescriptorToSecurityDescriptorW(
      sddl.as_ptr(),
      SDDL_REVISION_1,
      &mut attrs.lpSecurityDescriptor,
      null_mut(),
    ) == 0
    {
      return Err(Error::last_os_error());
    }
    let server = ServerOptions::new()
      .first_pipe_instance(true)
      .max_instances(1)
      .reject_remote_clients(true)
      .create_with_security_attributes_raw(pipe_name(sid, session), (&raw mut attrs).cast());
    LocalFree(attrs.lpSecurityDescriptor);
    server
  }
}

/// 发送授权参数前核对服务端会话和管道所有者，并允许接收进程激活窗口。
/// @since Beta v0.14.4
fn check_server(pipe: HANDLE, sid: &str, session: u32) -> io::Result<()> {
  let (mut actual, mut pid) = (0, 0);
  let (mut owner, mut descriptor) = (null_mut(), null_mut());
  // SAFETY: pipe 在调用期间由客户端持有，owner 指向返回的描述符，读取后释放。
  unsafe {
    if GetNamedPipeServerSessionId(pipe, &mut actual) == 0
      || actual != session
      || GetNamedPipeServerProcessId(pipe, &mut pid) == 0
    {
      return Err(ErrorKind::PermissionDenied.into());
    }
    let result = GetSecurityInfo(
      pipe,
      SE_KERNEL_OBJECT,
      OWNER_SECURITY_INFORMATION,
      &mut owner,
      null_mut(),
      null_mut(),
      null_mut(),
      &mut descriptor,
    );
    if result != 0 {
      return Err(Error::from_raw_os_error(result as i32));
    }
    let actual_sid = sid_string(owner);
    LocalFree(descriptor);
    if actual_sid? != sid {
      return Err(ErrorKind::PermissionDenied.into());
    }
    AllowSetForegroundWindow(pid);
  }
  Ok(())
}

/// 在单例插件退出进程之前尝试转发；没有管理员实例时继续正常启动。
/// @since Beta v0.14.4
pub(crate) fn forward_to_admin(raw: &str) -> bool {
  if !supported(raw) {
    return false;
  }
  let Ok((sid, session)) = identity() else { return false };
  let name = pipe_name(&sid, session);
  async_runtime::block_on(async {
    let send = async {
      let mut client = loop {
        match ClientOptions::new().open(&name) {
          Ok(client) => break client,
          Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
            sleep(Duration::from_millis(25)).await;
          }
          Err(e) => return Err(e),
        }
      };
      check_server(client.as_raw_handle(), &sid, session)?;
      client.write_u16(raw.len() as u16).await?;
      client.write_all(raw.as_bytes()).await?;
      client.read_u8().await
    };
    // 留出上一条连接超时并释放管道的时间。
    matches!(timeout(TIMEOUT * 2, send).await, Ok(Ok(1)))
  })
}

/// 每次连接只处理一个有长度上限的链接，授权参数仅交给原生回调校验。
/// @since Beta v0.14.4
async fn receive(server: &mut NamedPipeServer, session: u32, app: &AppHandle) -> io::Result<()> {
  let mut actual = 0;
  // SAFETY: server 持有已连接的管道，actual 为有效的会话编号输出地址。
  if unsafe { GetNamedPipeClientSessionId(server.as_raw_handle(), &mut actual) } == 0
    || actual != session
  {
    return Err(ErrorKind::PermissionDenied.into());
  }
  let mut buffer = [0; LIMIT];
  let len = server.read_u16().await? as usize;
  let bytes = buffer.get_mut(..len).ok_or(ErrorKind::InvalidData)?;
  server.read_exact(bytes).await?;
  let raw = str::from_utf8(bytes).map_err(|_| ErrorKind::InvalidData)?;
  if !supported(raw) {
    return Err(ErrorKind::InvalidData.into());
  }
  if !hutao::handle_callback(app, raw) {
    app.emit_to("TeyvatGuide", "active_deep_link", raw).map_err(Error::other)?;
  }
  server.write_u8(1).await?;
  // DisconnectNamedPipe 会丢弃尚未读取的确认字节，等客户端读完并关闭。
  let _ = server.read_u8().await;
  Ok(())
}

/// 持续接收协议，单次无效输入或超时不影响下一次连接。
/// @since Beta v0.14.4
async fn serve(app: AppHandle) -> io::Result<()> {
  let (sid, session) = identity()?;
  let mut server = create_server(&sid, session)?;
  loop {
    server.connect().await?;
    let _ = timeout(TIMEOUT, receive(&mut server, session, &app)).await;
    server.disconnect()?;
  }
}

/// 管理员实例单独监听协议，保留系统对其他窗口消息的权限隔离。
/// @since Beta v0.14.4
pub(crate) fn listen(app: AppHandle) {
  async_runtime::spawn(async move {
    if let Err(error) = serve(app).await {
      log::warn!("[deep-link] 管理员协议接收失败：{error}");
    }
  });
}
