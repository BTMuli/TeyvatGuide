//! 内容寻址游戏资源缓存、并发下载、限速与完整性校验。
//! @since Beta v0.14.2

use super::{
  hoyoplay::network_error,
  planner::{
    PlanDownload, PlanDownloadHashKind, cache_file_matches_async, cached_chunk_matches_async,
    remember_cache_validation,
  },
  sophon::{is_official_download_host, payload_url},
};
use futures_util::TryStreamExt;
use md5::{Digest as Md5Digest, Md5};
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, RANGE};
use std::{
  collections::HashMap,
  fs,
  future::Future,
  path::{Path, PathBuf},
  sync::{
    Arc, LazyLock, Mutex, Weak,
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
  },
  time::{Duration, Instant},
};
use tokio::{
  fs::OpenOptions,
  io::{AsyncWriteExt, BufWriter},
  sync::Mutex as AsyncMutex,
};
use xxhash_rust::xxh64::Xxh64;

const MAX_ATTEMPTS: usize = 4;
const DOWNLOAD_IO_STALL_TIMEOUT: Duration = Duration::from_secs(45);
const DOWNLOAD_CONTROL_POLL_INTERVAL: Duration = Duration::from_millis(100);
const WRITE_BUFFER_BYTES: usize = 256 * 1024;

/// 将时长转换为微秒并截断到 `u64` 上限。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `duration`: 标准库时长。
///
/// # 返回
/// 微秒数。
fn duration_micros(duration: Duration) -> u64 {
  duration.as_micros().min(u128::from(u64::MAX)) as u64
}

static DOWNLOAD_LOCKS: LazyLock<Mutex<HashMap<String, Weak<AsyncMutex<()>>>>> =
  LazyLock::new(|| Mutex::new(HashMap::new()));

pub(crate) struct RateLimiter {
  bytes_per_second: Option<u64>,
  state: AsyncMutex<RateState>,
}

struct RateState {
  started_at: Instant,
  bytes: u64,
}

pub(crate) struct DownloadedObject {
  pub(crate) cache_key: String,
  pub(crate) bytes: u64,
}

/// Aggregated timing and outcome counters for one install task.
///
/// The telemetry is intentionally detached from the download URL, cache key and local paths. It
/// is created by the owning task and is never stored in global state, so concurrent install tasks
/// cannot mix their samples.
pub(crate) struct DownloadTelemetry {
  started_at: Instant,
  heartbeat_count: AtomicU64,
  last_heartbeat_micros: AtomicU64,
  active_network_waits: AtomicUsize,
  active_local_writes: AtomicUsize,
  network_wait_operation_count: AtomicU64,
  local_write_operation_count: AtomicU64,
  local_written_bytes: AtomicU64,
  max_network_wait_micros: AtomicU64,
  max_local_write_micros: AtomicU64,
  network_wait_micros: AtomicU64,
  write_micros: AtomicU64,
  hash_micros: AtomicU64,
  file_sync_count: AtomicU64,
  file_sync_micros: AtomicU64,
  received_bytes: AtomicU64,
  in_flight_bytes: AtomicU64,
  cache_hits: AtomicU64,
  attempts: AtomicU64,
  successful_attempts: AtomicU64,
  failed_attempts: AtomicU64,
  retries: AtomicU64,
  aborted_objects: AtomicU64,
  publish_failures: AtomicU64,
  successful_objects: AtomicU64,
  failed_objects: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DownloadTelemetrySnapshot {
  pub(crate) heartbeat_count: u64,
  pub(crate) last_activity_age_millis: u64,
  pub(crate) active_network_waits: usize,
  pub(crate) active_local_writes: usize,
  pub(crate) network_wait_operation_count: u64,
  pub(crate) local_write_operation_count: u64,
  pub(crate) local_written_bytes: u64,
  pub(crate) max_network_wait_micros: u64,
  pub(crate) max_local_write_micros: u64,
  pub(crate) network_wait_micros: u64,
  pub(crate) write_micros: u64,
  pub(crate) hash_micros: u64,
  pub(crate) file_sync_count: u64,
  pub(crate) file_sync_micros: u64,
  pub(crate) received_bytes: u64,
  pub(crate) in_flight_bytes: u64,
  pub(crate) cache_hits: u64,
  pub(crate) attempts: u64,
  pub(crate) successful_attempts: u64,
  pub(crate) failed_attempts: u64,
  pub(crate) retries: u64,
  pub(crate) aborted_objects: u64,
  pub(crate) publish_failures: u64,
  pub(crate) successful_objects: u64,
  pub(crate) failed_objects: u64,
}

impl Default for DownloadTelemetry {
  /// 创建空的下载遥测计数器。
  ///
  /// @since Beta v0.12.1
  fn default() -> Self {
    Self {
      started_at: Instant::now(),
      heartbeat_count: AtomicU64::new(0),
      last_heartbeat_micros: AtomicU64::new(0),
      active_network_waits: AtomicUsize::new(0),
      active_local_writes: AtomicUsize::new(0),
      network_wait_operation_count: AtomicU64::new(0),
      local_write_operation_count: AtomicU64::new(0),
      local_written_bytes: AtomicU64::new(0),
      max_network_wait_micros: AtomicU64::new(0),
      max_local_write_micros: AtomicU64::new(0),
      network_wait_micros: AtomicU64::new(0),
      write_micros: AtomicU64::new(0),
      hash_micros: AtomicU64::new(0),
      file_sync_count: AtomicU64::new(0),
      file_sync_micros: AtomicU64::new(0),
      received_bytes: AtomicU64::new(0),
      in_flight_bytes: AtomicU64::new(0),
      cache_hits: AtomicU64::new(0),
      attempts: AtomicU64::new(0),
      successful_attempts: AtomicU64::new(0),
      failed_attempts: AtomicU64::new(0),
      retries: AtomicU64::new(0),
      aborted_objects: AtomicU64::new(0),
      publish_failures: AtomicU64::new(0),
      successful_objects: AtomicU64::new(0),
      failed_objects: AtomicU64::new(0),
    }
  }
}

#[derive(Clone, Copy)]
enum DownloadLiveStage {
  NetworkWait,
  LocalWrite,
}

struct DownloadLiveStageGuard {
  telemetry: Arc<DownloadTelemetry>,
  stage: DownloadLiveStage,
  started_at: Instant,
}

impl DownloadTelemetry {
  /// 创建共享下载遥测实例。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 返回
  /// 遥测实例。
  pub(crate) fn new() -> Arc<Self> {
    Arc::new(Self::default())
  }

  /// 生成当前遥测快照。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 返回
  /// 遥测快照。
  pub(crate) fn snapshot(&self) -> DownloadTelemetrySnapshot {
    let now_micros = duration_micros(self.started_at.elapsed());
    let last_heartbeat_micros = self.last_heartbeat_micros.load(Ordering::Acquire);
    DownloadTelemetrySnapshot {
      heartbeat_count: self.heartbeat_count.load(Ordering::Acquire),
      last_activity_age_millis: now_micros.saturating_sub(last_heartbeat_micros) / 1_000,
      active_network_waits: self.active_network_waits.load(Ordering::Acquire),
      active_local_writes: self.active_local_writes.load(Ordering::Acquire),
      network_wait_operation_count: self.network_wait_operation_count.load(Ordering::Relaxed),
      local_write_operation_count: self.local_write_operation_count.load(Ordering::Relaxed),
      local_written_bytes: self.local_written_bytes.load(Ordering::Relaxed),
      max_network_wait_micros: self.max_network_wait_micros.load(Ordering::Relaxed),
      max_local_write_micros: self.max_local_write_micros.load(Ordering::Relaxed),
      network_wait_micros: self.network_wait_micros.load(Ordering::Relaxed),
      write_micros: self.write_micros.load(Ordering::Relaxed),
      hash_micros: self.hash_micros.load(Ordering::Relaxed),
      file_sync_count: self.file_sync_count.load(Ordering::Relaxed),
      file_sync_micros: self.file_sync_micros.load(Ordering::Relaxed),
      received_bytes: self.received_bytes.load(Ordering::Relaxed),
      in_flight_bytes: self.in_flight_bytes.load(Ordering::Relaxed),
      cache_hits: self.cache_hits.load(Ordering::Relaxed),
      attempts: self.attempts.load(Ordering::Relaxed),
      successful_attempts: self.successful_attempts.load(Ordering::Relaxed),
      failed_attempts: self.failed_attempts.load(Ordering::Relaxed),
      retries: self.retries.load(Ordering::Relaxed),
      aborted_objects: self.aborted_objects.load(Ordering::Relaxed),
      publish_failures: self.publish_failures.load(Ordering::Relaxed),
      successful_objects: self.successful_objects.load(Ordering::Relaxed),
      failed_objects: self.failed_objects.load(Ordering::Relaxed),
    }
  }

  /// 开始一次下载尝试并创建尝试级遥测。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 返回
  /// 尝试级遥测。
  fn begin_attempt(self: &Arc<Self>) -> DownloadAttemptTelemetry {
    self.attempts.fetch_add(1, Ordering::Relaxed);
    DownloadAttemptTelemetry {
      telemetry: Arc::clone(self),
      network_wait_micros: 0,
      write_micros: 0,
      hash_micros: 0,
      file_sync_count: 0,
      file_sync_micros: 0,
      received_bytes: 0,
      committed: false,
    }
  }

  /// 记录一次缓存命中。
  ///
  /// @since Beta v0.12.1
  pub(crate) fn record_cache_hit(&self) {
    self.cache_hits.fetch_add(1, Ordering::Relaxed);
  }

  /// 记录一次重试。
  ///
  /// @since Beta v0.12.1
  fn record_retry(&self) {
    self.retries.fetch_add(1, Ordering::Relaxed);
  }

  /// 记录一次发布失败。
  ///
  /// @since Beta v0.12.1
  fn record_publish_failure(&self) {
    self.publish_failures.fetch_add(1, Ordering::Relaxed);
  }

  /// 开始一个下载阶段并返回守卫。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `stage`: 下载阶段。
  ///
  /// # 返回
  /// 阶段守卫。
  fn begin_live_stage(self: &Arc<Self>, stage: DownloadLiveStage) -> DownloadLiveStageGuard {
    match stage {
      DownloadLiveStage::NetworkWait => {
        let previous = self.active_network_waits.fetch_add(1, Ordering::AcqRel);
        if previous == 0 && self.network_wait_operation_count.load(Ordering::Relaxed) == 0 {
          log::info!("[game-package] 首个游戏资源下载请求已发出");
        }
      }
      DownloadLiveStage::LocalWrite => {
        self.active_local_writes.fetch_add(1, Ordering::AcqRel);
      }
    }
    self.heartbeat();
    DownloadLiveStageGuard { telemetry: Arc::clone(self), stage, started_at: Instant::now() }
  }

  /// 更新心跳时间与计数。
  ///
  /// @since Beta v0.12.1
  fn heartbeat(&self) {
    self.last_heartbeat_micros.store(duration_micros(self.started_at.elapsed()), Ordering::Release);
    self.heartbeat_count.fetch_add(1, Ordering::AcqRel);
  }
}

impl DownloadLiveStageGuard {
  /// 结束阶段并记录耗时与字节数。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `bytes`: 本阶段处理字节数。
  fn finish(self, bytes: u64) {
    let elapsed_micros = duration_micros(self.started_at.elapsed());
    match self.stage {
      DownloadLiveStage::NetworkWait => {
        self.telemetry.network_wait_operation_count.fetch_add(1, Ordering::Relaxed);
        self.telemetry.max_network_wait_micros.fetch_max(elapsed_micros, Ordering::Relaxed);
      }
      DownloadLiveStage::LocalWrite => {
        self.telemetry.local_write_operation_count.fetch_add(1, Ordering::Relaxed);
        self.telemetry.local_written_bytes.fetch_add(bytes, Ordering::Relaxed);
        self.telemetry.max_local_write_micros.fetch_max(elapsed_micros, Ordering::Relaxed);
      }
    }
  }
}

impl Drop for DownloadLiveStageGuard {
  /// 释放阶段并回退活跃计数。
  ///
  /// @since Beta v0.12.1
  fn drop(&mut self) {
    match self.stage {
      DownloadLiveStage::NetworkWait => {
        self.telemetry.active_network_waits.fetch_sub(1, Ordering::AcqRel);
      }
      DownloadLiveStage::LocalWrite => {
        self.telemetry.active_local_writes.fetch_sub(1, Ordering::AcqRel);
      }
    }
    self.telemetry.heartbeat();
  }
}

#[derive(Clone, Copy)]
enum DownloadObjectOutcome {
  Success,
  Aborted,
}

struct DownloadObjectTelemetry {
  telemetry: Arc<DownloadTelemetry>,
  outcome: Option<DownloadObjectOutcome>,
}

impl DownloadObjectTelemetry {
  /// 创建对象级遥测。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `telemetry`: 共享遥测。
  ///
  /// # 返回
  /// 对象级遥测。
  fn new(telemetry: Arc<DownloadTelemetry>) -> Self {
    Self { telemetry, outcome: None }
  }

  /// 记录对象最终结果。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `outcome`: 对象结果。
  fn finish(&mut self, outcome: DownloadObjectOutcome) {
    self.outcome = Some(outcome);
  }
}

impl Drop for DownloadObjectTelemetry {
  /// 按最终结果累加对象级计数器。
  ///
  /// @since Beta v0.12.1
  fn drop(&mut self) {
    match self.outcome {
      Some(DownloadObjectOutcome::Success) => {
        self.telemetry.successful_objects.fetch_add(1, Ordering::Relaxed);
      }
      Some(DownloadObjectOutcome::Aborted) => {
        self.telemetry.aborted_objects.fetch_add(1, Ordering::Relaxed);
      }
      None => {
        self.telemetry.failed_objects.fetch_add(1, Ordering::Relaxed);
      }
    }
  }
}

struct DownloadAttemptTelemetry {
  telemetry: Arc<DownloadTelemetry>,
  network_wait_micros: u64,
  write_micros: u64,
  hash_micros: u64,
  file_sync_count: u64,
  file_sync_micros: u64,
  received_bytes: u64,
  committed: bool,
}

impl DownloadAttemptTelemetry {
  /// 开始一次下载阶段。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `stage`: 下载阶段。
  ///
  /// # 返回
  /// 阶段守卫。
  fn begin_live_stage(&self, stage: DownloadLiveStage) -> DownloadLiveStageGuard {
    self.telemetry.begin_live_stage(stage)
  }

  /// 记录网络等待耗时。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `elapsed`: 耗时。
  fn record_network_wait(&mut self, elapsed: Duration) {
    self.network_wait_micros = self.network_wait_micros.saturating_add(duration_micros(elapsed));
  }

  /// 记录写入耗时。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `elapsed`: 耗时。
  fn record_write(&mut self, elapsed: Duration) {
    self.write_micros = self.write_micros.saturating_add(duration_micros(elapsed));
  }

  /// 记录哈希耗时。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `elapsed`: 耗时。
  fn record_hash(&mut self, elapsed: Duration) {
    self.hash_micros = self.hash_micros.saturating_add(duration_micros(elapsed));
  }

  /// 记录文件同步耗时与次数。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `elapsed`: 耗时。
  fn record_file_sync(&mut self, elapsed: Duration) {
    self.file_sync_count = self.file_sync_count.saturating_add(1);
    self.file_sync_micros = self.file_sync_micros.saturating_add(duration_micros(elapsed));
  }

  /// 记录已接收字节数并更新在途字节数。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `bytes`: 字节数。
  fn record_received_bytes(&mut self, bytes: u64) {
    self.received_bytes = self.received_bytes.saturating_add(bytes);
    self.telemetry.received_bytes.fetch_add(bytes, Ordering::Relaxed);
    self.telemetry.in_flight_bytes.fetch_add(bytes, Ordering::Relaxed);
  }

  /// 释放本次尝试的在途字节数。
  ///
  /// @since Beta v0.12.1
  fn release_in_flight_bytes(&self) {
    if self.received_bytes == 0 {
      return;
    }
    let mut current = self.telemetry.in_flight_bytes.load(Ordering::Relaxed);
    loop {
      let next = current.saturating_sub(self.received_bytes);
      match self.telemetry.in_flight_bytes.compare_exchange_weak(
        current,
        next,
        Ordering::AcqRel,
        Ordering::Relaxed,
      ) {
        Ok(_) => break,
        Err(actual) => current = actual,
      }
    }
  }

  /// 结束本次尝试并提交遥测。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `success`: 是否成功。
  fn finish(mut self, success: bool) {
    self.commit(success);
  }

  /// 将本次尝试耗时与结果提交到共享遥测。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `success`: 是否成功。
  fn commit(&mut self, success: bool) {
    if self.committed {
      return;
    }
    self.telemetry.network_wait_micros.fetch_add(self.network_wait_micros, Ordering::Relaxed);
    self.telemetry.write_micros.fetch_add(self.write_micros, Ordering::Relaxed);
    self.telemetry.hash_micros.fetch_add(self.hash_micros, Ordering::Relaxed);
    self.telemetry.file_sync_count.fetch_add(self.file_sync_count, Ordering::Relaxed);
    self.telemetry.file_sync_micros.fetch_add(self.file_sync_micros, Ordering::Relaxed);
    self.release_in_flight_bytes();
    if success {
      self.telemetry.successful_attempts.fetch_add(1, Ordering::Relaxed);
    } else {
      self.telemetry.failed_attempts.fetch_add(1, Ordering::Relaxed);
    }
    self.committed = true;
  }
}

impl Drop for DownloadAttemptTelemetry {
  /// 未提交时按失败提交遥测。
  ///
  /// @since Beta v0.12.1
  fn drop(&mut self) {
    self.commit(false);
  }
}

/// Controls whether a completed download must be durable across a crash before it is published.
///
/// `Recoverable` is only appropriate for task-private spool objects that can be revalidated and
/// downloaded again after a crash. It deliberately makes no cross-crash durability claim for the
/// file's page-cache contents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DownloadDurability {
  /// Flush and force the temporary file to stable storage before publishing it.
  Strict,
  /// Flush and close the temporary file, but leave forcing it to stable storage to a later
  /// checkpoint because the object is safe to redownload.
  Recoverable,
}

pub(crate) struct DownloadControl<'a> {
  task_id: &'a str,
  canceled: &'a AtomicBool,
  paused: &'a AtomicBool,
  limiter: &'a RateLimiter,
  durability: DownloadDurability,
  telemetry: Option<Arc<DownloadTelemetry>>,
  skip_initial_cache_check: bool,
}

impl<'a> DownloadControl<'a> {
  /// 构造下载控制参数。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `task_id`: 任务 ID。
  /// - `canceled`: 取消标志。
  /// - `paused`: 暂停标志。
  /// - `limiter`: 速率限制器。
  /// - `durability`: 持久化级别。
  ///
  /// # 返回
  /// 下载控制参数。
  pub(crate) fn new(
    task_id: &'a str,
    canceled: &'a AtomicBool,
    paused: &'a AtomicBool,
    limiter: &'a RateLimiter,
    durability: DownloadDurability,
  ) -> Self {
    Self {
      task_id,
      canceled,
      paused,
      limiter,
      durability,
      telemetry: None,
      skip_initial_cache_check: false,
    }
  }

  /// 绑定下载遥测。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `telemetry`: 共享遥测。
  ///
  /// # 返回
  /// 更新后的控制参数。
  pub(crate) fn with_telemetry(mut self, telemetry: Arc<DownloadTelemetry>) -> Self {
    self.telemetry = Some(telemetry);
    self
  }

  /// 跳过初始缓存命中检查。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 返回
  /// 更新后的控制参数。
  pub(crate) fn skip_initial_cache_check(mut self) -> Self {
    self.skip_initial_cache_check = true;
    self
  }
}

impl DownloadDurability {
  /// 判断是否需要在发布前强制落盘。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 返回
  /// 是否需要文件同步。
  fn requires_file_sync(self) -> bool {
    matches!(self, Self::Strict)
  }
}

impl RateLimiter {
  /// 创建速率限制器。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `bytes_per_second`: 每秒字节数上限。
  ///
  /// # 返回
  /// 速率限制器。
  pub(crate) fn new(bytes_per_second: Option<u64>) -> Self {
    Self {
      bytes_per_second,
      state: AsyncMutex::new(RateState { started_at: Instant::now(), bytes: 0 }),
    }
  }

  /// 按限速消费字节数，必要时等待。
  ///
  /// @since Beta v0.12.1
  ///
  /// # 参数
  /// - `bytes`: 本次字节数。
  async fn consume(&self, bytes: u64) {
    let Some(limit) = self.bytes_per_second else {
      return;
    };
    let delay = {
      let mut state = self.state.lock().await;
      if state.started_at.elapsed() > Duration::from_secs(10) {
        state.started_at = Instant::now();
        state.bytes = 0;
      }
      state.bytes = state.bytes.saturating_add(bytes);
      let expected = Duration::from_secs_f64(state.bytes as f64 / limit as f64);
      expected.saturating_sub(state.started_at.elapsed())
    };
    if !delay.is_zero() {
      tokio::time::sleep(delay).await;
    }
  }
}

/// 等待下载 I/O 完成，并在暂停、取消或超时后返回错误。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `future`: 待等待的 I/O future。
/// - `canceled`: 取消标志。
/// - `paused`: 暂停标志。
/// - `stall_timeout`: 停滞超时。
/// - `timeout_error`: 超时错误信息。
///
/// # 返回
/// - `Ok(F::Output)`: I/O 完成。
/// - `Err(String)`: 暂停、取消或超时。
async fn wait_for_download_io<F>(
  future: F,
  canceled: &AtomicBool,
  paused: &AtomicBool,
  stall_timeout: Duration,
  timeout_error: &'static str,
) -> Result<F::Output, String>
where
  F: Future,
{
  if paused.load(Ordering::Acquire) {
    return Err("任务已暂停".to_string());
  }
  if canceled.load(Ordering::Acquire) {
    return Err("任务已取消".to_string());
  }

  tokio::pin!(future);
  let timeout = tokio::time::sleep(stall_timeout);
  tokio::pin!(timeout);
  let deadline = Instant::now() + stall_timeout;
  loop {
    tokio::select! {
      result = &mut future => return Ok(result),
      () = &mut timeout => return Err(timeout_error.to_string()),
      () = tokio::time::sleep(DOWNLOAD_CONTROL_POLL_INTERVAL) => {
        if Instant::now() >= deadline {
          return Err(timeout_error.to_string());
        }
        if paused.load(Ordering::Acquire) {
          return Err("任务已暂停".to_string());
        }
        if canceled.load(Ordering::Acquire) {
          return Err("任务已取消".to_string());
        }
      }
    }
  }
}

/// 创建并校验下载缓存根目录。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `task_root`: 任务根目录。
///
/// # 返回
/// - `Ok(PathBuf)`: 缓存目录路径。
/// - `Err(String)`: 创建或校验失败的错误描述。
pub(crate) fn prepare_cache_root(task_root: &Path) -> Result<PathBuf, String> {
  let cache_root = task_root.join("cache/chunks");
  fs::create_dir_all(&cache_root).map_err(|error| format!("创建游戏资源缓存目录失败：{error}"))?;
  reject_reparse_point(task_root)?;
  reject_reparse_point(&task_root.join("cache"))?;
  reject_reparse_point(&cache_root)?;
  Ok(cache_root)
}

/// 下载单个游戏资源对象到缓存并校验发布。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `client`: HTTP 客户端。
/// - `cache_root`: 缓存根目录。
/// - `download`: 下载计划。
/// - `control`: 下载控制参数。
///
/// # 返回
/// - `Ok(DownloadedObject)`: 已下载对象。
/// - `Err(String)`: 下载或校验失败的错误描述。
pub(crate) async fn download_object(
  client: &reqwest::Client,
  cache_root: &Path,
  download: &PlanDownload,
  control: DownloadControl<'_>,
) -> Result<DownloadedObject, String> {
  let DownloadControl {
    task_id,
    canceled,
    paused,
    limiter,
    durability,
    telemetry,
    skip_initial_cache_check,
  } = control;
  let mut object_telemetry =
    telemetry.as_ref().map(|value| DownloadObjectTelemetry::new(Arc::clone(value)));
  if download.hash_kind == PlanDownloadHashKind::UnsupportedPatchRange {
    return Err("当前阶段不支持下载无法独立校验的 patch Range".to_string());
  }
  let lock = download_lock(&download.cache_key)?;
  let _guard = lock.lock().await;
  if !skip_initial_cache_check && cached_chunk_matches_async(cache_root, download).await {
    if let Some(telemetry) = telemetry.as_ref() {
      telemetry.record_cache_hit();
    }
    if let Some(object_telemetry) = object_telemetry.as_mut() {
      object_telemetry.finish(DownloadObjectOutcome::Success);
    }
    return Ok(DownloadedObject {
      cache_key: download.cache_key.clone(),
      bytes: download.compressed_size,
    });
  }
  let target = cache_root.join(&download.cache_key);
  let partial = cache_root.join(format!("{}.part.{task_id}", download.cache_key));
  let mut last_error = String::new();
  for attempt in 0..MAX_ATTEMPTS {
    if paused.load(Ordering::Acquire) {
      remove_partial(&partial).await;
      if let Some(object_telemetry) = object_telemetry.as_mut() {
        object_telemetry.finish(DownloadObjectOutcome::Aborted);
      }
      return Err("任务已暂停".to_string());
    }
    if canceled.load(Ordering::Acquire) {
      remove_partial(&partial).await;
      if let Some(object_telemetry) = object_telemetry.as_mut() {
        object_telemetry.finish(DownloadObjectOutcome::Aborted);
      }
      return Err("任务已取消".to_string());
    }
    let mut attempt_telemetry = telemetry.as_ref().map(|value| value.begin_attempt());
    let result = download_once(
      client,
      download,
      &target,
      &partial,
      canceled,
      paused,
      limiter,
      durability,
      attempt_telemetry.as_mut(),
    )
    .await;
    match result {
      Ok(()) => {
        if let Some(attempt_telemetry) = attempt_telemetry.take() {
          attempt_telemetry.finish(true);
        }
        if paused.load(Ordering::Acquire) {
          remove_partial(&partial).await;
          if let Some(object_telemetry) = object_telemetry.as_mut() {
            object_telemetry.finish(DownloadObjectOutcome::Aborted);
          }
          return Err("任务已暂停".to_string());
        }
        if tokio::fs::try_exists(&target).await.unwrap_or(false) {
          if cache_file_matches_async(target.clone(), download.clone()).await {
            remove_partial(&partial).await;
            if let Some(object_telemetry) = object_telemetry.as_mut() {
              object_telemetry.finish(DownloadObjectOutcome::Success);
            }
            return Ok(DownloadedObject {
              cache_key: download.cache_key.clone(),
              bytes: download.compressed_size,
            });
          }
          if let Err(error) = tokio::fs::remove_file(&target).await {
            if let Some(telemetry) = telemetry.as_ref() {
              telemetry.record_publish_failure();
            }
            return Err(format!("清理损坏缓存文件失败：{error}"));
          }
        }
        let live_stage =
          telemetry.as_ref().map(|value| value.begin_live_stage(DownloadLiveStage::LocalWrite));
        let rename_result = tokio::fs::rename(&partial, &target).await;
        if let Some(live_stage) = live_stage {
          live_stage.finish(0);
        }
        if let Err(error) = rename_result {
          if let Some(telemetry) = telemetry.as_ref() {
            telemetry.record_publish_failure();
          }
          return Err(format!("提交游戏资源缓存失败：{error}"));
        }
        let metadata = match tokio::fs::symlink_metadata(&target).await {
          Ok(metadata) => metadata,
          Err(error) => {
            if let Some(telemetry) = telemetry.as_ref() {
              telemetry.record_publish_failure();
            }
            return Err(format!("读取已提交游戏资源缓存失败：{error}"));
          }
        };
        if !metadata.is_file() || metadata.len() != download.compressed_size {
          let _ = tokio::fs::remove_file(&target).await;
          if let Some(telemetry) = telemetry.as_ref() {
            telemetry.record_publish_failure();
          }
          return Err("已提交游戏资源缓存的类型或大小无效".to_string());
        }
        #[cfg(target_os = "windows")]
        {
          use std::os::windows::fs::MetadataExt;
          use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
          if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            let _ = tokio::fs::remove_file(&target).await;
            if let Some(telemetry) = telemetry.as_ref() {
              telemetry.record_publish_failure();
            }
            return Err("已提交游戏资源缓存不能是重解析点".to_string());
          }
        }
        remember_cache_validation(cache_root, download, &metadata);
        if let Some(object_telemetry) = object_telemetry.as_mut() {
          object_telemetry.finish(DownloadObjectOutcome::Success);
        }
        return Ok(DownloadedObject {
          cache_key: download.cache_key.clone(),
          bytes: download.compressed_size,
        });
      }
      Err(error) => last_error = error,
    }
    if is_permanent_download_setup_error(&last_error) {
      log::error!("[game-package] 游戏资源下载地址不可用：{last_error}");
      remove_partial(&partial).await;
      return Err(last_error);
    }
    if paused.load(Ordering::Acquire) {
      remove_partial(&partial).await;
      if let Some(object_telemetry) = object_telemetry.as_mut() {
        object_telemetry.finish(DownloadObjectOutcome::Aborted);
      }
      return Err("任务已暂停".to_string());
    }
    if canceled.load(Ordering::Acquire) {
      remove_partial(&partial).await;
      if let Some(object_telemetry) = object_telemetry.as_mut() {
        object_telemetry.finish(DownloadObjectOutcome::Aborted);
      }
      return Err("任务已取消".to_string());
    }
    if attempt + 1 < MAX_ATTEMPTS {
      if let Some(telemetry) = telemetry.as_ref() {
        telemetry.record_retry();
      }
      let jitter = download.cache_key.as_bytes().first().copied().unwrap_or_default() as u64 % 200;
      tokio::time::sleep(Duration::from_millis((1_u64 << attempt) * 500 + jitter)).await;
    }
  }
  remove_partial(&partial).await;
  Err(format!("游戏资源下载重试后仍失败：{last_error}"))
}

/// 执行一次资源下载，写入临时文件并校验哈希。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `client`: HTTP 客户端。
/// - `download`: 下载计划。
/// - `target`: 目标缓存文件。
/// - `partial`: 临时文件路径。
/// - `canceled`: 取消标志。
/// - `paused`: 暂停标志。
/// - `limiter`: 速率限制器。
/// - `durability`: 持久化级别。
/// - `telemetry`: 尝试级遥测。
///
/// # 返回
/// - `Ok(())`: 下载并校验成功。
/// - `Err(String)`: 下载失败的错误描述。
async fn download_once(
  client: &reqwest::Client,
  download: &PlanDownload,
  target: &Path,
  partial: &Path,
  canceled: &AtomicBool,
  paused: &AtomicBool,
  limiter: &RateLimiter,
  durability: DownloadDurability,
  mut telemetry: Option<&mut DownloadAttemptTelemetry>,
) -> Result<(), String> {
  let url = download_url(download)?;
  let mut request = client.get(url);
  if let (Some(start), Some(length)) = (download.range_start, download.range_length) {
    let end = start.checked_add(length - 1).ok_or_else(|| "下载 Range 溢出".to_string())?;
    request = request.header(RANGE, format!("bytes={start}-{end}"));
  }
  let send_started_at = Instant::now();
  let live_stage =
    telemetry.as_deref().map(|value| value.begin_live_stage(DownloadLiveStage::NetworkWait));
  let prepare = async {
    reject_existing_link(target).await?;
    remove_partial(partial).await;
    Ok::<(), String>(())
  };
  let (response, prepare_result) = tokio::join!(
    wait_for_download_io(
      request.send(),
      canceled,
      paused,
      DOWNLOAD_IO_STALL_TIMEOUT,
      "等待游戏资源响应超时",
    ),
    prepare,
  );
  if let Some(live_stage) = live_stage {
    live_stage.finish(0);
  }
  if let Some(telemetry) = telemetry.as_deref_mut() {
    telemetry.record_network_wait(send_started_at.elapsed());
  }
  prepare_result?;
  let response = response?.map_err(|error| network_error("下载游戏资源", &error))?;
  if download.range_start.is_some() {
    if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
      return Err("资源服务器未按请求返回 Range 数据".to_string());
    }
    validate_content_range(response.headers().get(CONTENT_RANGE), download)?;
  } else if !response.status().is_success() {
    return Err(format!("下载游戏资源失败：HTTP {}", response.status().as_u16()));
  }
  if let Some(length) = response.headers().get(CONTENT_LENGTH) {
    let length = length.to_str().ok().and_then(|value| value.parse::<u64>().ok());
    if length != Some(download.compressed_size) {
      return Err("资源响应长度与计划不一致".to_string());
    }
  }
  let live_stage =
    telemetry.as_deref().map(|value| value.begin_live_stage(DownloadLiveStage::LocalWrite));
  let file_result = wait_for_download_io(
    OpenOptions::new().create_new(true).write(true).open(partial),
    canceled,
    paused,
    DOWNLOAD_IO_STALL_TIMEOUT,
    "创建资源下载临时文件超时：长时间无法写入",
  )
  .await;
  if let Some(live_stage) = live_stage {
    live_stage.finish(0);
  }
  let file = file_result?.map_err(|error| format!("创建资源下载临时文件失败：{error}"))?;
  let mut writer = BufWriter::with_capacity(WRITE_BUFFER_BYTES, file);
  let mut stream = response.bytes_stream();
  let mut bytes = 0_u64;
  let mut xxhasher = Xxh64::new(0);
  let mut md5hasher = <Md5 as Md5Digest>::new();
  loop {
    let body_started_at = Instant::now();
    let live_stage =
      telemetry.as_deref().map(|value| value.begin_live_stage(DownloadLiveStage::NetworkWait));
    let next_chunk = wait_for_download_io(
      stream.try_next(),
      canceled,
      paused,
      DOWNLOAD_IO_STALL_TIMEOUT,
      "读取游戏资源超时：长时间未收到数据",
    )
    .await;
    if let Some(live_stage) = live_stage {
      live_stage.finish(0);
    }
    if let Some(telemetry) = telemetry.as_deref_mut() {
      telemetry.record_network_wait(body_started_at.elapsed());
    }
    let Some(chunk) = next_chunk?.map_err(|error| network_error("读取游戏资源", &error))?
    else {
      break;
    };
    if paused.load(Ordering::Acquire) {
      drop(writer);
      remove_partial(partial).await;
      return Err("任务已暂停".to_string());
    }
    if canceled.load(Ordering::Acquire) {
      drop(writer);
      remove_partial(partial).await;
      return Err("任务已取消".to_string());
    }
    if let Some(telemetry) = telemetry.as_deref_mut() {
      telemetry.record_received_bytes(chunk.len() as u64);
    }
    limiter.consume(chunk.len() as u64).await;
    bytes = bytes.checked_add(chunk.len() as u64).ok_or_else(|| "下载资源大小溢出".to_string())?;
    if bytes > download.compressed_size {
      return Err("下载资源超过计划大小".to_string());
    }
    let write_started_at = Instant::now();
    let live_stage =
      telemetry.as_deref().map(|value| value.begin_live_stage(DownloadLiveStage::LocalWrite));
    let write_result = wait_for_download_io(
      writer.write_all(&chunk),
      canceled,
      paused,
      DOWNLOAD_IO_STALL_TIMEOUT,
      "写入资源下载临时文件超时：长时间无法写入",
    )
    .await;
    let written_bytes = write_result
      .as_ref()
      .ok()
      .and_then(|result| result.as_ref().ok())
      .map_or(0, |_| chunk.len() as u64);
    if let Some(live_stage) = live_stage {
      live_stage.finish(written_bytes);
    }
    if let Some(telemetry) = telemetry.as_deref_mut() {
      telemetry.record_write(write_started_at.elapsed());
    }
    write_result?.map_err(|error| format!("写入资源下载临时文件失败：{error}"))?;
    let hash_started_at = Instant::now();
    match download.hash_kind {
      PlanDownloadHashKind::XxHash64 => xxhasher.update(&chunk),
      PlanDownloadHashKind::Md5 => md5hasher.update(&chunk),
      PlanDownloadHashKind::UnsupportedPatchRange => {
        return Err("当前阶段不支持校验 patch Range".to_string());
      }
    }
    if let Some(telemetry) = telemetry.as_deref_mut() {
      telemetry.record_hash(hash_started_at.elapsed());
    }
  }
  if bytes != download.compressed_size {
    return Err("下载资源大小与计划不一致".to_string());
  }
  let hash_started_at = Instant::now();
  let actual_hash = match download.hash_kind {
    PlanDownloadHashKind::XxHash64 => format!("{:016x}", xxhasher.digest()),
    PlanDownloadHashKind::Md5 => hex::encode(md5hasher.finalize()),
    PlanDownloadHashKind::UnsupportedPatchRange => {
      return Err("当前阶段不支持校验 patch Range".to_string());
    }
  };
  if let Some(telemetry) = telemetry.as_deref_mut() {
    telemetry.record_hash(hash_started_at.elapsed());
  }
  if !actual_hash.eq_ignore_ascii_case(&download.expected_hash) {
    drop(writer);
    remove_partial(partial).await;
    return Err("下载资源 hash 校验失败".to_string());
  }
  let flush_started_at = Instant::now();
  let live_stage =
    telemetry.as_deref().map(|value| value.begin_live_stage(DownloadLiveStage::LocalWrite));
  let flush_result = wait_for_download_io(
    writer.flush(),
    canceled,
    paused,
    DOWNLOAD_IO_STALL_TIMEOUT,
    "刷新资源下载缓冲超时：长时间无法写入",
  )
  .await;
  if let Some(live_stage) = live_stage {
    live_stage.finish(0);
  }
  if let Some(telemetry) = telemetry.as_deref_mut() {
    telemetry.record_write(flush_started_at.elapsed());
  }
  flush_result?.map_err(|error| format!("刷新资源下载缓冲区失败：{error}"))?;
  let file = writer.into_inner();
  if durability.requires_file_sync() {
    let sync_started_at = Instant::now();
    let live_stage =
      telemetry.as_deref().map(|value| value.begin_live_stage(DownloadLiveStage::LocalWrite));
    let sync_result = wait_for_download_io(
      file.sync_all(),
      canceled,
      paused,
      DOWNLOAD_IO_STALL_TIMEOUT,
      "同步资源下载临时文件超时：长时间无法写入",
    )
    .await;
    if let Some(live_stage) = live_stage {
      live_stage.finish(0);
    }
    if let Some(telemetry) = telemetry.as_deref_mut() {
      telemetry.record_file_sync(sync_started_at.elapsed());
    }
    sync_result?.map_err(|error| format!("刷新资源下载临时文件失败：{error}"))?;
  }
  drop(file);
  Ok(())
}

/// 校验 Range 响应头与下载计划一致。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `header`: `Content-Range` 头。
/// - `download`: 下载计划。
///
/// # 返回
/// - `Ok(())`: 范围一致。
/// - `Err(String)`: 范围不一致的错误描述。
fn validate_content_range(
  header: Option<&reqwest::header::HeaderValue>,
  download: &PlanDownload,
) -> Result<(), String> {
  let value = header
    .and_then(|header| header.to_str().ok())
    .ok_or_else(|| "Range 响应缺少 Content-Range".to_string())?;
  let expected_start = download.range_start.ok_or_else(|| "Range 计划缺少起点".to_string())?;
  let expected_length = download.range_length.ok_or_else(|| "Range 计划缺少长度".to_string())?;
  let expected_end =
    expected_start.checked_add(expected_length - 1).ok_or_else(|| "Range 计划溢出".to_string())?;
  let range = value
    .strip_prefix("bytes ")
    .and_then(|value| value.split_once('/').map(|parts| parts.0))
    .and_then(|value| value.split_once('-'))
    .and_then(|(start, end)| Some((start.parse::<u64>().ok()?, end.parse::<u64>().ok()?)));
  if range != Some((expected_start, expected_end)) {
    return Err("Range 响应范围与计划不一致".to_string());
  }
  Ok(())
}

/// 取得指定缓存键的下载互斥锁。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `cache_key`: 缓存键。
///
/// # 返回
/// - `Ok(Arc<AsyncMutex<()>>)`: 互斥锁。
/// - `Err(String)`: 锁损坏的错误描述。
fn download_lock(cache_key: &str) -> Result<Arc<AsyncMutex<()>>, String> {
  let mut locks = DOWNLOAD_LOCKS.lock().map_err(|_| "游戏资源下载锁已损坏".to_string())?;
  if let Some(lock) = locks.get(cache_key).and_then(Weak::upgrade) {
    return Ok(lock);
  }
  locks.retain(|_, lock| lock.strong_count() > 0);
  let lock = Arc::new(AsyncMutex::new(()));
  locks.insert(cache_key.to_string(), Arc::downgrade(&lock));
  Ok(lock)
}

/// 拒绝已存在路径为符号链接、目录或重解析点。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `path`: 目标路径。
///
/// # 返回
/// - `Ok(())`: 路径安全或不存在。
/// - `Err(String)`: 路径不安全的错误描述。
async fn reject_existing_link(path: &Path) -> Result<(), String> {
  match tokio::fs::symlink_metadata(path).await {
    Ok(metadata) if metadata.file_type().is_symlink() => {
      Err("游戏资源缓存路径不能是符号链接".to_string())
    }
    Ok(metadata) if metadata.is_dir() => Err("游戏资源缓存目标不能是目录".to_string()),
    Ok(metadata) => {
      #[cfg(target_os = "windows")]
      {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
          return Err("游戏资源缓存目标不能是重解析点".to_string());
        }
      }
      #[cfg(not(target_os = "windows"))]
      let _ = metadata;
      Ok(())
    }
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(format!("读取游戏资源缓存目标状态失败：{error}")),
  }
}

/// 拒绝缓存目录为符号链接或重解析点。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `path`: 目录路径。
///
/// # 返回
/// - `Ok(())`: 目录安全。
/// - `Err(String)`: 目录不安全的错误描述。
fn reject_reparse_point(path: &Path) -> Result<(), String> {
  let metadata =
    fs::symlink_metadata(path).map_err(|error| format!("读取游戏资源缓存目录状态失败：{error}"))?;
  if metadata.file_type().is_symlink() {
    return Err("游戏资源缓存目录不能是符号链接".to_string());
  }
  #[cfg(target_os = "windows")]
  {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
      return Err("游戏资源缓存目录不能是重解析点".to_string());
    }
  }
  Ok(())
}

/// 清理下载临时文件，不存在或清理失败仅记录。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `path`: 临时文件路径。
async fn remove_partial(path: &Path) {
  if let Err(error) = tokio::fs::remove_file(path).await
    && error.kind() != std::io::ErrorKind::NotFound
  {
    log::warn!("[game-package] 清理任务私有下载临时文件失败：{error}");
  }
}

/// 判断下载错误是否为无需重试的永久设置错误。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `error`: 错误文本。
///
/// # 返回
/// 是否为永久错误。
fn is_permanent_download_setup_error(error: &str) -> bool {
  error.contains("下载地址") || error.contains("主机不受信任") || error.contains("字段无效")
}

/// 水合并校验资源下载 URL。
///
/// @since Beta v0.12.1
///
/// # 参数
/// - `download`: 下载计划。
///
/// # 返回
/// - `Ok(Url)`: 下载 URL。
/// - `Err(String)`: 地址无效或主机不受信任的错误描述。
fn download_url(download: &PlanDownload) -> Result<reqwest::Url, String> {
  if download.url_prefix.is_empty() {
    return Err("游戏资源下载地址未水合，请重新评估或恢复安装计划".to_string());
  }
  if download.cache_key.starts_with("sdk-")
    && download.cache_key.ends_with(".zip")
    && download.id == download.cache_key
    && download.url_suffix.is_empty()
  {
    let parsed =
      reqwest::Url::parse(&download.url_prefix).map_err(|_| "安装资源下载地址无效".to_string())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "https"
      || !parsed.username().is_empty()
      || parsed.password().is_some()
      || !is_official_download_host(host)
    {
      return Err("安装资源下载地址主机不受信任".to_string());
    }
    return Ok(parsed);
  }
  payload_url(&download.url_prefix, &download.url_suffix, &download.id)
}
