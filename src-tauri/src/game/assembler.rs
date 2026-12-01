//! 将已验证的 manifest-diff 计划流式组装到任务 staging 目录。
//! @since Beta v0.14.2

use super::{
  model::PackagePlanStrategy,
  path_guard::{
    prepare_guarded_manifest_directory, prepare_manifest_output_file,
    resolve_optional_manifest_file,
  },
  planner::{
    PayloadEncoding, PersistedPlan, PlanAsset, PlanChunk, PlanDownload, PlanPatch,
    cached_chunk_matches, invalidate_cached_download,
  },
};
use md5::{Digest, Md5};
use std::{
  collections::{HashMap, HashSet},
  fs::{self, File, OpenOptions},
  io::{BufReader, Read, Seek, SeekFrom, Write},
  path::{Path, PathBuf},
  sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    mpsc,
  },
  time::Instant,
};

const COPY_BUFFER_SIZE: usize = 128 * 1024;
const MIN_ASSEMBLY_CONCURRENCY: usize = 4;
pub(crate) const DOWNLOAD_CACHE_INTEGRITY_ERROR_PREFIX: &str = "下载缓存完整性复验失败：";
pub(crate) const RESOURCE_CHUNK_INTEGRITY_ERROR_PREFIX: &str = "资源 chunk 完整性复验失败：";

/// 从缓存完整性错误文本中提取 chunk ID。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `error`: 错误文本。
///
/// # 返回
/// chunk ID，无法识别时返回 `None`。
pub(crate) fn cache_integrity_chunk_id(error: &str) -> Option<&str> {
  error
    .strip_prefix(DOWNLOAD_CACHE_INTEGRITY_ERROR_PREFIX)
    .or_else(|| error.strip_prefix(RESOURCE_CHUNK_INTEGRITY_ERROR_PREFIX))
}

/// 已成功写入 staging 的资源统计。
#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct AssemblySummary {
  pub(crate) asset_count: usize,
  pub(crate) assembled_bytes: u64,
}

/// 单资产组装时，首选源内容无法使用的原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AssetFallbackReason {
  SourceMissing,
  SourceMismatch,
  ReuseChunkMismatch,
}

/// 单资产组装结果；仅源内容异常允许调用方激活完整 chunk 回退。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AssetAssemblyOutcome {
  Assembled,
  AlreadyTarget,
  FallbackRequired(AssetFallbackReason),
}

/// 组装过程中的内部错误。
///
/// 源文件缺失或内容不匹配必须沿着类型通道传递到单资产入口；缓存、路径安全、
/// 磁盘写入和取消等错误则保持普通失败，不能被调用方误判为可回退源异常。
#[derive(Debug)]
enum AssetAssemblyError {
  Source { reason: AssetFallbackReason, message: String, actual_md5: Option<String> },
  Other(String),
}

impl AssetAssemblyError {
  fn source(reason: AssetFallbackReason, message: impl Into<String>) -> Self {
    Self::Source { reason, message: message.into(), actual_md5: None }
  }

  fn other(message: impl Into<String>) -> Self {
    Self::Other(message.into())
  }

  fn into_message(self) -> String {
    match self {
      Self::Source { message, .. } | Self::Other(message) => message,
    }
  }

  fn into_outcome(self) -> Result<AssetAssemblyOutcome, String> {
    match self {
      Self::Source { reason, .. } => Ok(AssetAssemblyOutcome::FallbackRequired(reason)),
      Self::Other(message) => Err(message),
    }
  }
}

impl From<String> for AssetAssemblyError {
  fn from(message: String) -> Self {
    Self::Other(message)
  }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InstallAssetValidationKind {
  Missing,
  ContentMismatch,
  Unsafe,
  Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InstallAssetValidationFailure {
  pub(crate) asset_index: usize,
  pub(crate) path: String,
  pub(crate) kind: InstallAssetValidationKind,
  pub(crate) message: String,
}

impl InstallAssetValidationFailure {
  /// 判断该失败是否可通过自动修复恢复。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 返回
  /// 是否可修复。
  pub(crate) fn repairable(&self) -> bool {
    matches!(
      self.kind,
      InstallAssetValidationKind::Missing | InstallAssetValidationKind::ContentMismatch
    )
  }
}

/// Scalar timing counters for one full-install asset assembly operation.
///
/// The counters intentionally contain no asset, chunk, cache-key, or path
/// identity.  A caller can aggregate them into a task-level performance
/// record without emitting per-chunk diagnostics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct AssemblyTiming {
  pub(crate) zstd_decode_read_micros: u64,
  pub(crate) zstd_decode_read_count: u64,
  pub(crate) zstd_decode_read_bytes: u64,
  pub(crate) chunk_md5_micros: u64,
  pub(crate) chunk_md5_count: u64,
  pub(crate) chunk_md5_bytes: u64,
  pub(crate) asset_md5_micros: u64,
  pub(crate) asset_md5_count: u64,
  pub(crate) asset_md5_bytes: u64,
  pub(crate) staging_file_sync_micros: u64,
  pub(crate) staging_file_sync_count: u64,
  pub(crate) staging_file_sync_bytes: u64,
}

impl AssemblyTiming {
  /// 记录一次 zstd 解码读取。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `elapsed_micros`: 耗时微秒。
  /// - `bytes`: 字节数。
  fn record_zstd_decode_read(&mut self, elapsed_micros: u64, bytes: u64) {
    self.zstd_decode_read_micros = self.zstd_decode_read_micros.saturating_add(elapsed_micros);
    self.zstd_decode_read_count = self.zstd_decode_read_count.saturating_add(1);
    self.zstd_decode_read_bytes = self.zstd_decode_read_bytes.saturating_add(bytes);
  }

  /// 记录一次 chunk MD5 计算。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `elapsed_micros`: 耗时微秒。
  /// - `bytes`: 字节数。
  fn record_chunk_md5(&mut self, elapsed_micros: u64, bytes: u64) {
    self.chunk_md5_micros = self.chunk_md5_micros.saturating_add(elapsed_micros);
    self.chunk_md5_count = self.chunk_md5_count.saturating_add(1);
    self.chunk_md5_bytes = self.chunk_md5_bytes.saturating_add(bytes);
  }

  /// 记录一次资源 MD5 计算。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `elapsed_micros`: 耗时微秒。
  /// - `bytes`: 字节数。
  fn record_asset_md5(&mut self, elapsed_micros: u64, bytes: u64) {
    self.asset_md5_micros = self.asset_md5_micros.saturating_add(elapsed_micros);
    self.asset_md5_count = self.asset_md5_count.saturating_add(1);
    self.asset_md5_bytes = self.asset_md5_bytes.saturating_add(bytes);
  }

  /// 记录一次 staging 文件同步。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `elapsed_micros`: 耗时微秒。
  /// - `bytes`: 字节数。
  fn record_staging_file_sync(&mut self, elapsed_micros: u64, bytes: u64) {
    self.staging_file_sync_micros = self.staging_file_sync_micros.saturating_add(elapsed_micros);
    self.staging_file_sync_count = self.staging_file_sync_count.saturating_add(1);
    self.staging_file_sync_bytes = self.staging_file_sync_bytes.saturating_add(bytes);
  }
}

/// Per-attempt counter for bytes successfully written to staging output.
///
/// @since Beta v0.13.0
pub(crate) struct AssemblyWriteProgress {
  written_bytes: AtomicU64,
}

impl AssemblyWriteProgress {
  /// 创建一个空的组装写入进度计数器。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 返回
  /// 可共享的写入进度计数器。
  pub(crate) fn new() -> Arc<Self> {
    Arc::new(Self { written_bytes: AtomicU64::new(0) })
  }

  /// 返回当前组装尝试已成功写入的字节数。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 返回
  /// 已成功写入的字节数。
  pub(crate) fn written_bytes(&self) -> u64 {
    self.written_bytes.load(Ordering::Relaxed)
  }
}

/// Shared live stage counters for telemetry views of one install pipeline.
///
/// @since Beta v0.13.0
struct AssemblyTelemetryCounters {
  started_at: Instant,
  heartbeat_count: AtomicU64,
  last_heartbeat_micros: AtomicU64,
  active_reads: AtomicUsize,
  active_writes: AtomicUsize,
  active_hashes: AtomicUsize,
  active_syncs: AtomicUsize,
  read_operations: AtomicU64,
  write_operations: AtomicU64,
  hash_operations: AtomicU64,
  sync_operations: AtomicU64,
  read_bytes: AtomicU64,
  written_bytes: AtomicU64,
  hashed_bytes: AtomicU64,
  read_micros: AtomicU64,
  write_micros: AtomicU64,
  hash_micros: AtomicU64,
  sync_micros: AtomicU64,
  max_read_micros: AtomicU64,
  max_write_micros: AtomicU64,
  max_hash_micros: AtomicU64,
  max_sync_micros: AtomicU64,
}

impl Default for AssemblyTelemetryCounters {
  /// 创建空的组装遥测计数器。
  ///
  /// @since Beta v0.13.0
  fn default() -> Self {
    Self {
      started_at: Instant::now(),
      heartbeat_count: AtomicU64::new(0),
      last_heartbeat_micros: AtomicU64::new(0),
      active_reads: AtomicUsize::new(0),
      active_writes: AtomicUsize::new(0),
      active_hashes: AtomicUsize::new(0),
      active_syncs: AtomicUsize::new(0),
      read_operations: AtomicU64::new(0),
      write_operations: AtomicU64::new(0),
      hash_operations: AtomicU64::new(0),
      sync_operations: AtomicU64::new(0),
      read_bytes: AtomicU64::new(0),
      written_bytes: AtomicU64::new(0),
      hashed_bytes: AtomicU64::new(0),
      read_micros: AtomicU64::new(0),
      write_micros: AtomicU64::new(0),
      hash_micros: AtomicU64::new(0),
      sync_micros: AtomicU64::new(0),
      max_read_micros: AtomicU64::new(0),
      max_write_micros: AtomicU64::new(0),
      max_hash_micros: AtomicU64::new(0),
      max_sync_micros: AtomicU64::new(0),
    }
  }
}

/// Live stage counters for one install pipeline.
///
/// Unlike [`AssemblyTiming`], these counters are updated at operation boundaries so a watchdog
/// can distinguish an active read, write, hash, or file sync that has stopped returning.
///
/// @since Beta v0.13.0
pub(crate) struct AssemblyTelemetry {
  counters: Arc<AssemblyTelemetryCounters>,
  write_progress: Option<Arc<AssemblyWriteProgress>>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct AssemblyTelemetrySnapshot {
  pub(crate) heartbeat_count: u64,
  pub(crate) last_activity_age_millis: u64,
  pub(crate) active_reads: usize,
  pub(crate) active_writes: usize,
  pub(crate) active_hashes: usize,
  pub(crate) active_syncs: usize,
  pub(crate) read_operations: u64,
  pub(crate) write_operations: u64,
  pub(crate) hash_operations: u64,
  pub(crate) sync_operations: u64,
  pub(crate) read_bytes: u64,
  pub(crate) written_bytes: u64,
  pub(crate) hashed_bytes: u64,
  pub(crate) read_micros: u64,
  pub(crate) write_micros: u64,
  pub(crate) hash_micros: u64,
  pub(crate) sync_micros: u64,
  pub(crate) max_read_micros: u64,
  pub(crate) max_write_micros: u64,
  pub(crate) max_hash_micros: u64,
  pub(crate) max_sync_micros: u64,
}

impl Default for AssemblyTelemetry {
  /// 创建空的组装遥测计数器。
  ///
  /// @since Beta v0.13.0
  fn default() -> Self {
    Self { counters: Arc::new(AssemblyTelemetryCounters::default()), write_progress: None }
  }
}

#[derive(Clone, Copy)]
enum AssemblyLiveStage {
  Read,
  Write,
  Hash,
  Sync,
}

struct AssemblyLiveStageGuard<'a> {
  telemetry: &'a AssemblyTelemetry,
  stage: AssemblyLiveStage,
  started_at: Instant,
}

impl AssemblyTelemetry {
  /// 创建共享组装遥测实例。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 返回
  /// 遥测实例。
  pub(crate) fn new() -> Arc<Self> {
    Arc::new(Self::default())
  }

  /// 为当前遥测创建一个绑定独立写入进度的视图。
  ///
  /// 视图共享全局阶段计数器，但仅把成功的写阶段字节数写入给定的尝试计数器。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 参数
  /// - `progress`: 当前组装尝试的写入进度计数器。
  ///
  /// # 返回
  /// 绑定了写入进度的遥测视图。
  pub(crate) fn with_write_progress(&self, progress: Arc<AssemblyWriteProgress>) -> Arc<Self> {
    Arc::new(Self { counters: Arc::clone(&self.counters), write_progress: Some(progress) })
  }

  /// 生成当前遥测快照。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 返回
  /// 遥测快照。
  pub(crate) fn snapshot(&self) -> AssemblyTelemetrySnapshot {
    let counters = &self.counters;
    let now_micros = duration_micros(counters.started_at.elapsed());
    let last_heartbeat_micros = counters.last_heartbeat_micros.load(Ordering::Acquire);
    AssemblyTelemetrySnapshot {
      heartbeat_count: counters.heartbeat_count.load(Ordering::Acquire),
      last_activity_age_millis: now_micros.saturating_sub(last_heartbeat_micros) / 1_000,
      active_reads: counters.active_reads.load(Ordering::Acquire),
      active_writes: counters.active_writes.load(Ordering::Acquire),
      active_hashes: counters.active_hashes.load(Ordering::Acquire),
      active_syncs: counters.active_syncs.load(Ordering::Acquire),
      read_operations: counters.read_operations.load(Ordering::Relaxed),
      write_operations: counters.write_operations.load(Ordering::Relaxed),
      hash_operations: counters.hash_operations.load(Ordering::Relaxed),
      sync_operations: counters.sync_operations.load(Ordering::Relaxed),
      read_bytes: counters.read_bytes.load(Ordering::Relaxed),
      written_bytes: counters.written_bytes.load(Ordering::Relaxed),
      hashed_bytes: counters.hashed_bytes.load(Ordering::Relaxed),
      read_micros: counters.read_micros.load(Ordering::Relaxed),
      write_micros: counters.write_micros.load(Ordering::Relaxed),
      hash_micros: counters.hash_micros.load(Ordering::Relaxed),
      sync_micros: counters.sync_micros.load(Ordering::Relaxed),
      max_read_micros: counters.max_read_micros.load(Ordering::Relaxed),
      max_write_micros: counters.max_write_micros.load(Ordering::Relaxed),
      max_hash_micros: counters.max_hash_micros.load(Ordering::Relaxed),
      max_sync_micros: counters.max_sync_micros.load(Ordering::Relaxed),
    }
  }

  /// 开始一个组装阶段并返回守卫。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 参数
  /// - `stage`: 组装阶段。
  ///
  /// # 返回
  /// 阶段守卫。
  fn begin(&self, stage: AssemblyLiveStage) -> AssemblyLiveStageGuard<'_> {
    let counters = &self.counters;
    match stage {
      AssemblyLiveStage::Read => counters.active_reads.fetch_add(1, Ordering::AcqRel),
      AssemblyLiveStage::Write => counters.active_writes.fetch_add(1, Ordering::AcqRel),
      AssemblyLiveStage::Hash => counters.active_hashes.fetch_add(1, Ordering::AcqRel),
      AssemblyLiveStage::Sync => counters.active_syncs.fetch_add(1, Ordering::AcqRel),
    };
    self.heartbeat();
    AssemblyLiveStageGuard { telemetry: self, stage, started_at: Instant::now() }
  }

  /// 更新心跳时间与计数。
  ///
  /// @since Beta v0.13.0
  fn heartbeat(&self) {
    self
      .counters
      .last_heartbeat_micros
      .store(duration_micros(self.counters.started_at.elapsed()), Ordering::Release);
    self.counters.heartbeat_count.fetch_add(1, Ordering::AcqRel);
  }
}

impl AssemblyLiveStageGuard<'_> {
  /// 结束阶段并记录耗时与字节数。
  ///
  /// @since Beta v0.13.0
  ///
  /// # 参数
  /// - `bytes`: 本阶段处理字节数。
  fn finish(self, bytes: u64) {
    let elapsed_micros = duration_micros(self.started_at.elapsed());
    let counters = &self.telemetry.counters;
    match self.stage {
      AssemblyLiveStage::Read => {
        counters.read_operations.fetch_add(1, Ordering::Relaxed);
        counters.read_bytes.fetch_add(bytes, Ordering::Relaxed);
        counters.read_micros.fetch_add(elapsed_micros, Ordering::Relaxed);
        counters.max_read_micros.fetch_max(elapsed_micros, Ordering::Relaxed);
      }
      AssemblyLiveStage::Write => {
        counters.write_operations.fetch_add(1, Ordering::Relaxed);
        counters.written_bytes.fetch_add(bytes, Ordering::Relaxed);
        counters.write_micros.fetch_add(elapsed_micros, Ordering::Relaxed);
        counters.max_write_micros.fetch_max(elapsed_micros, Ordering::Relaxed);
        if let Some(progress) = self.telemetry.write_progress.as_ref() {
          progress.written_bytes.fetch_add(bytes, Ordering::Relaxed);
        }
      }
      AssemblyLiveStage::Hash => {
        counters.hash_operations.fetch_add(1, Ordering::Relaxed);
        counters.hashed_bytes.fetch_add(bytes, Ordering::Relaxed);
        counters.hash_micros.fetch_add(elapsed_micros, Ordering::Relaxed);
        counters.max_hash_micros.fetch_max(elapsed_micros, Ordering::Relaxed);
      }
      AssemblyLiveStage::Sync => {
        counters.sync_operations.fetch_add(1, Ordering::Relaxed);
        counters.sync_micros.fetch_add(elapsed_micros, Ordering::Relaxed);
        counters.max_sync_micros.fetch_max(elapsed_micros, Ordering::Relaxed);
      }
    }
  }
}

impl Drop for AssemblyLiveStageGuard<'_> {
  /// 释放阶段并回退活跃计数。
  ///
  /// @since Beta v0.13.0
  fn drop(&mut self) {
    let counters = &self.telemetry.counters;
    match self.stage {
      AssemblyLiveStage::Read => counters.active_reads.fetch_sub(1, Ordering::AcqRel),
      AssemblyLiveStage::Write => counters.active_writes.fetch_sub(1, Ordering::AcqRel),
      AssemblyLiveStage::Hash => counters.active_hashes.fetch_sub(1, Ordering::AcqRel),
      AssemblyLiveStage::Sync => counters.active_syncs.fetch_sub(1, Ordering::AcqRel),
    };
    self.telemetry.heartbeat();
  }
}

/// 将时长转换为微秒并截断到 `u64` 上限。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `duration`: 标准库时长。
///
/// # 返回
/// 微秒数。
fn duration_micros(duration: std::time::Duration) -> u64 {
  duration.as_micros().min(u128::from(u64::MAX)) as u64
}

/// Progress reported after a game asset has been fully assembled and verified.
///
/// The byte counters intentionally describe output game assets, rather than
/// downloaded payloads.  This keeps assembly progress independent from the
/// download counters shown by the task journal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AssemblyProgress {
  pub(crate) completed_count: usize,
  pub(crate) total_count: usize,
  pub(crate) completed_bytes: u64,
  pub(crate) total_bytes: u64,
  pub(crate) current_file: Option<String>,
}

/// Immutable, reusable lookup for downloads in a full-install plan.
///
/// The index stores only the download id and its position in the plan.  It
/// therefore avoids cloning every [`PlanDownload`] while remaining owned and
/// safe to share between assembly workers.  Callers must keep using the same
/// immutable plan that was passed to [`Self::from_plan`].
#[derive(Debug)]
pub(crate) struct FullInstallDownloadIndex {
  by_id: HashMap<String, usize>,
}

impl FullInstallDownloadIndex {
  /// 从全新安装计划构建下载索引。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `plan`: 资源计划。
  ///
  /// # 返回
  /// - `Ok(Self)`: 下载索引。
  /// - `Err(String)`: 下载项重复的错误描述。
  pub(crate) fn from_plan(plan: &PersistedPlan) -> Result<Self, String> {
    let mut by_id = HashMap::with_capacity(plan.downloads.len());
    for (index, download) in plan.downloads.iter().enumerate() {
      if by_id.insert(download.id.clone(), index).is_some() {
        return Err(format!("全新安装计划下载项重复：{}", download.id));
      }
    }
    Ok(Self { by_id })
  }

  /// 按下载 ID 返回计划中的下载项。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `plan`: 资源计划。
  /// - `id`: 下载 ID。
  ///
  /// # 返回
  /// 下载项或 `None`。
  pub(crate) fn get<'a>(&self, plan: &'a PersistedPlan, id: &str) -> Option<&'a PlanDownload> {
    self.by_id.get(id).and_then(|index| plan.downloads.get(*index))
  }
}

struct FullInstallDownloadLookup<'a> {
  plan: &'a PersistedPlan,
  index: &'a FullInstallDownloadIndex,
}

trait DownloadLookup {
  /// 按 ID 查找下载项。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `id`: 下载 ID。
  ///
  /// # 返回
  /// 下载项或 `None`。
  fn get(&self, id: &str) -> Option<&PlanDownload>;
}

impl DownloadLookup for HashMap<&str, &PlanDownload> {
  /// 从 HashMap 中查找下载项。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `id`: 下载 ID。
  ///
  /// # 返回
  /// 下载项或 `None`。
  fn get(&self, id: &str) -> Option<&PlanDownload> {
    HashMap::get(self, id).copied()
  }
}

impl DownloadLookup for FullInstallDownloadLookup<'_> {
  /// 通过索引查找下载项。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `id`: 下载 ID。
  ///
  /// # 返回
  /// 下载项或 `None`。
  fn get(&self, id: &str) -> Option<&PlanDownload> {
    self.index.get(self.plan, id)
  }
}

/// 组装并校验单个全新安装资源。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `download_index`: 下载索引。
/// - `asset_index`: 资源游标。
/// - `staging_root`: staging 根目录。
/// - `shared_cache_root`: 共享缓存根目录。
/// - `spool_root`: spool 根目录。
/// - `canceled`: 取消标志。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
pub(crate) fn assemble_full_install_asset(
  plan: &PersistedPlan,
  download_index: &FullInstallDownloadIndex,
  asset_index: usize,
  staging_root: &Path,
  shared_cache_root: &Path,
  spool_root: &Path,
  canceled: &AtomicBool,
) -> Result<(), String> {
  assemble_full_install_asset_inner(
    plan,
    download_index,
    asset_index,
    staging_root,
    shared_cache_root,
    spool_root,
    canceled,
    None,
    None,
  )
}

/// Assemble one full-install asset while writing timing counters into a
/// caller-owned observer.  The observer makes partial timing available to the
/// caller even when the assembly returns an error, without changing the
/// existing `String` error contract.
#[allow(dead_code)]
pub(crate) fn assemble_full_install_asset_with_timing_observer(
  plan: &PersistedPlan,
  download_index: &FullInstallDownloadIndex,
  asset_index: usize,
  staging_root: &Path,
  shared_cache_root: &Path,
  spool_root: &Path,
  canceled: &AtomicBool,
  timing: &mut AssemblyTiming,
) -> Result<(), String> {
  assemble_full_install_asset_inner(
    plan,
    download_index,
    asset_index,
    staging_root,
    shared_cache_root,
    spool_root,
    canceled,
    Some(timing),
    None,
  )
}

/// 组装单个全新安装资源并写入遥测与计时。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `download_index`: 下载索引。
/// - `asset_index`: 资源游标。
/// - `staging_root`: staging 根目录。
/// - `shared_cache_root`: 共享缓存根目录。
/// - `spool_root`: spool 根目录。
/// - `canceled`: 取消标志。
/// - `timing`: 组装计时。
/// - `telemetry`: 组装遥测。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
pub(crate) fn assemble_full_install_asset_with_observers(
  plan: &PersistedPlan,
  download_index: &FullInstallDownloadIndex,
  asset_index: usize,
  staging_root: &Path,
  shared_cache_root: &Path,
  spool_root: &Path,
  canceled: &AtomicBool,
  timing: &mut AssemblyTiming,
  telemetry: &AssemblyTelemetry,
) -> Result<(), String> {
  assemble_full_install_asset_inner(
    plan,
    download_index,
    asset_index,
    staging_root,
    shared_cache_root,
    spool_root,
    canceled,
    Some(timing),
    Some(telemetry),
  )
}

/// 组装单个全新安装资源的内部实现。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `download_index`: 下载索引。
/// - `asset_index`: 资源游标。
/// - `staging_root`: staging 根目录。
/// - `shared_cache_root`: 共享缓存根目录。
/// - `spool_root`: spool 根目录。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_full_install_asset_inner(
  plan: &PersistedPlan,
  download_index: &FullInstallDownloadIndex,
  asset_index: usize,
  staging_root: &Path,
  shared_cache_root: &Path,
  spool_root: &Path,
  canceled: &AtomicBool,
  mut timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  if plan.strategy != PackagePlanStrategy::Full {
    return Err("安装组装器只接受 Full 计划".to_string());
  }
  let asset = plan.assets.get(asset_index).ok_or_else(|| "安装资源游标越界".to_string())?;
  let downloads = FullInstallDownloadLookup { plan, index: download_index };
  validate_asset_layout(asset, &downloads)?;
  let output = prepare_manifest_output_file(staging_root, &asset.name)?;
  if output.exists()
    && verified_asset_file_with_timing(&output, asset, canceled, timing.as_deref_mut(), telemetry)?
  {
    return Ok(());
  }
  assemble_asset_with_fallback_with_timing(
    asset,
    &downloads,
    staging_root,
    shared_cache_root,
    spool_root,
    staging_root,
    canceled,
    timing,
    telemetry,
  )
}

/// 从逐文件证据和必要的内容复验中重建可恢复的已完成资源集合。
///
/// 缺失或内容损坏的资源按“尚未完成”返回，路径安全和环境错误则阻止继续安装。
pub(crate) fn discover_completed_install_assets(
  plan: &PersistedPlan,
  task_root: &Path,
  staging_root: &Path,
  canceled: &AtomicBool,
) -> Result<HashSet<usize>, String> {
  if plan.strategy != PackagePlanStrategy::Full {
    return Err("安装组装器只接受 Full 计划".to_string());
  }
  let root_identity = super::installer::directory_identity(staging_root)?;
  let mut completed = super::evidence::trusted_asset_indices(task_root, plan, staging_root)?;
  for (index, asset) in plan.assets.iter().enumerate() {
    if completed.contains(&index) {
      continue;
    }
    match validate_install_asset_with_evidence(
      plan,
      task_root,
      staging_root,
      asset,
      index,
      root_identity,
      canceled,
    ) {
      Ok(()) => {
        completed.insert(index);
      }
      Err(failure) if failure.repairable() => {
        super::evidence::invalidate_asset_evidence(task_root, plan, index)?;
      }
      Err(failure) => return Err(failure.message),
    }
  }
  Ok(completed)
}

/// 校验全部主资源，返回首个可用于自动修复决策的结构化失败。
pub(crate) fn validate_full_install_assets_for_repair(
  plan: &PersistedPlan,
  task_root: &Path,
  staging_root: &Path,
  canceled: &AtomicBool,
) -> Result<(), InstallAssetValidationFailure> {
  let root_identity = super::installer::directory_identity(staging_root).map_err(|message| {
    InstallAssetValidationFailure {
      asset_index: 0,
      path: String::new(),
      kind: InstallAssetValidationKind::Other,
      message,
    }
  })?;
  for (index, asset) in plan.assets.iter().enumerate() {
    validate_install_asset_with_evidence(
      plan,
      task_root,
      staging_root,
      asset,
      index,
      root_identity,
      canceled,
    )?;
  }
  Ok(())
}

/// 校验单个已安装资源，必要时重建逐文件证据。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `task_root`: 任务根目录。
/// - `staging_root`: staging 根目录。
/// - `asset`: 资源。
/// - `index`: 资源游标。
/// - `root_identity`: staging 目录身份。
/// - `canceled`: 取消标志。
///
/// # 返回
/// - `Ok(())`: 资源可信。
/// - `Err(InstallAssetValidationFailure)`: 结构化校验失败。
fn validate_install_asset_with_evidence(
  plan: &PersistedPlan,
  task_root: &Path,
  staging_root: &Path,
  asset: &PlanAsset,
  index: usize,
  root_identity: (u64, u64),
  canceled: &AtomicBool,
) -> Result<(), InstallAssetValidationFailure> {
  let failure = |kind, message| InstallAssetValidationFailure {
    asset_index: index,
    path: asset.name.clone(),
    kind,
    message,
  };
  check_canceled(canceled)
    .map_err(|message| failure(InstallAssetValidationKind::Other, message))?;
  let path = prepare_manifest_output_file(staging_root, &asset.name)
    .map_err(|message| failure(InstallAssetValidationKind::Unsafe, message))?;
  // 单条旧证据或损坏证据不阻止内容复验；可信状态仍必须由实际文件重新建立。
  let evidence = super::evidence::load_asset_evidence(task_root, plan, index).ok().flatten();
  let trusted = evidence.as_ref().is_some_and(|evidence| {
    evidence.path == asset.name
      && evidence.expected_size == asset.size
      && evidence.expected_md5.eq_ignore_ascii_case(&asset.md5)
      && evidence.actual_size == asset.size
      && evidence.actual_md5.eq_ignore_ascii_case(&asset.md5)
      && evidence.staging_volume_serial == root_identity.0
      && evidence.staging_file_id == root_identity.1
      && super::evidence::file_matches_evidence(staging_root, evidence).unwrap_or(false)
  });
  if trusted {
    return Ok(());
  }
  let metadata = fs::symlink_metadata(&path).map_err(|error| {
    let kind = if error.kind() == std::io::ErrorKind::NotFound {
      InstallAssetValidationKind::Missing
    } else {
      InstallAssetValidationKind::Other
    };
    failure(kind, format!("读取已完成安装资源失败：{}：{error}", asset.name))
  })?;
  if metadata.file_type().is_symlink() || !metadata.is_file() {
    return Err(failure(
      InstallAssetValidationKind::Unsafe,
      format!("已完成安装资源不是普通文件：{}", asset.name),
    ));
  }
  let verified = verified_asset_file_with_timing(&path, asset, canceled, None, None)
    .map_err(|message| failure(InstallAssetValidationKind::Other, message))?;
  if !verified {
    return Err(failure(
      InstallAssetValidationKind::ContentMismatch,
      format!("已完成安装资源校验失败：{}", asset.name),
    ));
  }
  super::evidence::capture_and_persist_asset_evidence(task_root, plan, index, staging_root)
    .map_err(|message| failure(InstallAssetValidationKind::Other, message))?;
  Ok(())
}

/// 组装 manifest-diff 计划并上报进度。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `game_root`: 游戏根目录。
/// - `task_root`: 任务根目录。
/// - `canceled`: 取消标志。
/// - `concurrency`: 并发数。
/// - `progress`: 进度回调。
///
/// # 返回
/// - `Ok(AssemblySummary)`: 组装摘要。
/// - `Err(String)`: 组装失败的错误描述。
pub(crate) fn assemble_manifest_plan_with_progress_concurrent<F>(
  plan: &PersistedPlan,
  game_root: &Path,
  task_root: &Path,
  canceled: &AtomicBool,
  concurrency: usize,
  mut progress: F,
) -> Result<AssemblySummary, String>
where
  F: FnMut(&AssemblyProgress),
{
  check_canceled(canceled)?;
  let staging_root =
    prepare_guarded_manifest_directory(task_root, &format!("tasks/{}/staging", plan.plan_id))?;
  assemble_manifest_plan_to_root_with_progress_concurrent(
    plan,
    game_root,
    task_root,
    &staging_root,
    canceled,
    concurrency,
    &mut progress,
  )
}

/// Assemble a manifest-diff or patch plan with bounded file-level parallelism.
pub(crate) fn assemble_plan_to_root_with_progress_concurrent<F>(
  plan: &PersistedPlan,
  game_root: &Path,
  task_root: &Path,
  output_root: &Path,
  canceled: &AtomicBool,
  concurrency: usize,
  mut progress: F,
) -> Result<AssemblySummary, String>
where
  F: FnMut(&AssemblyProgress),
{
  match plan.strategy {
    PackagePlanStrategy::ManifestDiff => assemble_manifest_plan_to_root_with_progress_concurrent(
      plan,
      game_root,
      task_root,
      output_root,
      canceled,
      concurrency,
      &mut progress,
    ),
    PackagePlanStrategy::Patch => assemble_patch_plan_to_root_with_progress_concurrent(
      plan,
      game_root,
      task_root,
      output_root,
      canceled,
      concurrency,
      &mut progress,
    ),
    PackagePlanStrategy::Full => Err("全新安装计划必须使用专用安装组装器".to_string()),
  }
}

/// Assemble and verify one manifest-diff or patch asset after all of its download inputs exist.
pub(crate) fn assemble_plan_asset_to_root(
  plan: &PersistedPlan,
  asset_index: usize,
  game_root: &Path,
  task_root: &Path,
  output_root: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  assemble_plan_asset_with_source_error(
    plan,
    asset_index,
    game_root,
    task_root,
    output_root,
    canceled,
    telemetry,
  )
  .map_err(AssetAssemblyError::into_message)
}

/// Assemble one asset and classify failures caused by its local source data.
pub(crate) fn assemble_plan_asset_with_source_outcome(
  plan: &PersistedPlan,
  asset_index: usize,
  game_root: &Path,
  task_root: &Path,
  output_root: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<AssetAssemblyOutcome, String> {
  let asset = plan.assets.get(asset_index).ok_or_else(|| "资源组装游标越界".to_string())?;
  let capable = plan.target == super::model::PackagePlanTarget::Main && plan.fallback.is_some();
  // 同路径 patch 的源哈希可以同时命中目标，不重复读取整文件。
  let snapshot = if capable
    && asset
      .patch
      .as_ref()
      .is_some_and(|patch| patch.original_name == asset.name && patch.original_size == asset.size)
  {
    super::evidence::snapshot_target_file(plan, asset_index, game_root)?
  } else {
    None
  };
  let result = assemble_plan_asset_with_source_error(
    plan,
    asset_index,
    game_root,
    task_root,
    output_root,
    canceled,
    telemetry,
  );
  match result {
    Ok(()) => Ok(AssetAssemblyOutcome::Assembled),
    Err(AssetAssemblyError::Source { reason, actual_md5, .. }) if capable => {
      // 确认首选临时输出已清理后才允许跳过或追加回退空间。
      let output = prepare_manifest_output_file(output_root, &asset.name)?;
      remove_stale_partial(&partial_path(&output)?)?;
      let target_matches = match (snapshot.as_ref(), actual_md5.as_deref()) {
        (Some(snapshot), Some(actual_md5)) => super::evidence::persist_target_evidence_from_hash(
          task_root,
          plan,
          asset_index,
          game_root,
          snapshot,
          actual_md5,
        )?,
        _ => super::evidence::verify_and_persist_target_evidence(
          task_root,
          plan,
          asset_index,
          game_root,
          canceled,
        )?,
      };
      if target_matches {
        Ok(AssetAssemblyOutcome::AlreadyTarget)
      } else {
        Ok(AssetAssemblyOutcome::FallbackRequired(reason))
      }
    }
    Err(error) => error.into_outcome(),
  }
}

fn assemble_plan_asset_with_source_error(
  plan: &PersistedPlan,
  asset_index: usize,
  game_root: &Path,
  task_root: &Path,
  output_root: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), AssetAssemblyError> {
  check_canceled(canceled)?;
  let asset = plan.assets.get(asset_index).ok_or_else(|| "资源组装游标越界".to_string())?;
  let cache_root = task_root.join("cache").join("chunks");
  let downloads = plan
    .downloads
    .iter()
    .map(|download| (download.id.as_str(), download))
    .collect::<HashMap<_, _>>();
  match plan.strategy {
    PackagePlanStrategy::ManifestDiff => {
      validate_asset_layout(asset, &downloads)?;
      assemble_asset_with_timing(
        asset,
        &downloads,
        game_root,
        &cache_root,
        &cache_root,
        None,
        output_root,
        canceled,
        None,
        telemetry,
      )
    }
    PackagePlanStrategy::Patch => {
      let patch =
        asset.patch.as_ref().ok_or_else(|| format!("patch 资源缺少差分元数据：{}", asset.name))?;
      let download = downloads
        .get(patch.id.as_str())
        .ok_or_else(|| format!("patch 资源缺少下载缓存：{}", asset.name))?;
      assemble_patch_asset_with_source_error(
        asset,
        patch,
        download,
        game_root,
        &cache_root,
        output_root,
        canceled,
        telemetry,
      )
    }
    PackagePlanStrategy::Full => {
      Err(AssetAssemblyError::other("全新安装计划必须使用专用安装组装器"))
    }
  }
}

/// 返回默认组装并发数。
///
/// @since Beta v0.12.3
///
/// # 返回
/// 并发数。
pub(crate) fn default_assembly_concurrency() -> usize {
  assembly_concurrency_from_parallelism(
    std::thread::available_parallelism().ok().map(|value| value.get()),
  )
}

/// 由可用并行度计算组装并发数。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `parallelism`: 可用并行度。
///
/// # 返回
/// 并发数。
fn assembly_concurrency_from_parallelism(parallelism: Option<usize>) -> usize {
  parallelism.unwrap_or(MIN_ASSEMBLY_CONCURRENCY).max(MIN_ASSEMBLY_CONCURRENCY)
}

/// 将 manifest-diff 计划组装到指定输出目录并上报进度。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `game_root`: 游戏根目录。
/// - `task_root`: 任务根目录。
/// - `output_root`: 输出目录。
/// - `canceled`: 取消标志。
/// - `concurrency`: 并发数。
/// - `progress`: 进度回调。
///
/// # 返回
/// - `Ok(AssemblySummary)`: 组装摘要。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_manifest_plan_to_root_with_progress_concurrent<F>(
  plan: &PersistedPlan,
  game_root: &Path,
  task_root: &Path,
  output_root: &Path,
  canceled: &AtomicBool,
  concurrency: usize,
  mut progress: F,
) -> Result<AssemblySummary, String>
where
  F: FnMut(&AssemblyProgress),
{
  if plan.strategy != PackagePlanStrategy::ManifestDiff {
    return Err("当前组装器只支持 manifest-diff 资源计划".to_string());
  }
  check_canceled(canceled)?;
  let cache_root = task_root.join("cache").join("chunks");
  let downloads = plan
    .downloads
    .iter()
    .map(|download| (download.id.as_str(), download))
    .collect::<HashMap<_, _>>();
  for asset in &plan.assets {
    validate_asset_layout(asset, &downloads)?;
  }
  let (total_count, total_bytes) = assembly_totals(plan)?;
  assemble_assets_parallel(
    &plan.assets,
    concurrency,
    canceled,
    |_, asset| assemble_asset(asset, &downloads, game_root, &cache_root, output_root, canceled),
    total_count,
    total_bytes,
    &mut progress,
  )
}

/// 将 patch 计划组装到指定输出目录并上报进度。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
/// - `game_root`: 游戏根目录。
/// - `task_root`: 任务根目录。
/// - `output_root`: 输出目录。
/// - `canceled`: 取消标志。
/// - `concurrency`: 并发数。
/// - `progress`: 进度回调。
///
/// # 返回
/// - `Ok(AssemblySummary)`: 组装摘要。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_patch_plan_to_root_with_progress_concurrent<F>(
  plan: &PersistedPlan,
  game_root: &Path,
  task_root: &Path,
  output_root: &Path,
  canceled: &AtomicBool,
  concurrency: usize,
  mut progress: F,
) -> Result<AssemblySummary, String>
where
  F: FnMut(&AssemblyProgress),
{
  if plan.strategy != PackagePlanStrategy::Patch {
    return Err("当前差分组装器只支持 patch 资源计划".to_string());
  }
  check_canceled(canceled)?;
  let cache_root = task_root.join("cache").join("chunks");
  let downloads = plan
    .downloads
    .iter()
    .map(|download| (download.id.as_str(), download))
    .collect::<HashMap<_, _>>();
  for asset in &plan.assets {
    let patch =
      asset.patch.as_ref().ok_or_else(|| format!("patch 资源缺少差分元数据：{}", asset.name))?;
    downloads
      .get(patch.id.as_str())
      .ok_or_else(|| format!("patch 资源缺少下载缓存：{}", asset.name))?;
  }
  let (total_count, total_bytes) = assembly_totals(plan)?;
  assemble_assets_parallel(
    &plan.assets,
    concurrency,
    canceled,
    |_, asset| {
      let patch =
        asset.patch.as_ref().ok_or_else(|| format!("patch 资源缺少差分元数据：{}", asset.name))?;
      let download = downloads
        .get(patch.id.as_str())
        .ok_or_else(|| format!("patch 资源缺少下载缓存：{}", asset.name))?;
      assemble_patch_asset(
        asset,
        patch,
        download,
        game_root,
        &cache_root,
        output_root,
        canceled,
        None,
      )
    },
    total_count,
    total_bytes,
    &mut progress,
  )
}

/// 并发组装资源并汇总进度。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `assets`: 资源列表。
/// - `concurrency`: 并发数。
/// - `canceled`: 取消标志。
/// - `assemble`: 单个资源组装函数。
/// - `total_count`: 资源总数。
/// - `total_bytes`: 总字节数。
/// - `progress`: 进度回调。
///
/// # 返回
/// - `Ok(AssemblySummary)`: 组装摘要。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_assets_parallel<F, P>(
  assets: &[PlanAsset],
  concurrency: usize,
  canceled: &AtomicBool,
  assemble: F,
  total_count: usize,
  total_bytes: u64,
  mut progress: P,
) -> Result<AssemblySummary, String>
where
  F: Fn(usize, &PlanAsset) -> Result<(), String> + Sync,
  P: FnMut(&AssemblyProgress),
{
  if assets.is_empty() {
    return Ok(AssemblySummary::default());
  }
  let worker_count = assets.len().min(concurrency.max(1));
  let next = AtomicUsize::new(0);
  let error = Mutex::new(None::<String>);
  let (sender, receiver) = mpsc::channel::<usize>();
  let summary = std::thread::scope(|scope| {
    for _ in 0..worker_count {
      let sender = sender.clone();
      let next = &next;
      let error = &error;
      let assets = assets;
      let canceled = canceled;
      let assemble = &assemble;
      scope.spawn(move || {
        loop {
          if canceled.load(Ordering::Acquire)
            || error.lock().ok().is_some_and(|guard| guard.is_some())
          {
            return;
          }
          let index = next.fetch_add(1, Ordering::Relaxed);
          if index >= assets.len() {
            return;
          }
          match assemble(index, &assets[index]) {
            Ok(()) => {
              let _ = sender.send(index);
            }
            Err(message) => {
              if let Ok(mut slot) = error.lock() {
                if slot.is_none() {
                  *slot = Some(message);
                }
              }
              return;
            }
          }
        }
      });
    }
    drop(sender);
    let mut summary = AssemblySummary::default();
    for index in receiver {
      summary.asset_count += 1;
      summary.assembled_bytes = summary.assembled_bytes.saturating_add(assets[index].size);
      report_asset_progress(
        &mut progress,
        summary.asset_count,
        total_count,
        summary.assembled_bytes,
        total_bytes,
        &assets[index].name,
      );
    }
    summary
  });
  if let Some(message) = error.lock().map_err(|_| "组装 worker 错误锁已损坏".to_string())?.clone()
  {
    return Err(message);
  }
  check_canceled(canceled)?;
  if summary.asset_count != assets.len() {
    return Err("组装 worker 未完成全部资源".to_string());
  }
  Ok(summary)
}

/// 计算资源计划的总数与总字节数。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `plan`: 资源计划。
///
/// # 返回
/// - `Ok((usize, u64))`: 资源数与字节数。
/// - `Err(String)`: 大小溢出的错误描述。
fn assembly_totals(plan: &PersistedPlan) -> Result<(usize, u64), String> {
  let total_bytes = plan.assets.iter().try_fold(0_u64, |total, asset| {
    total.checked_add(asset.size).ok_or_else(|| "组装资源总大小溢出".to_string())
  })?;
  Ok((plan.assets.len(), total_bytes))
}

/// 向前端回调上报单个资源组装进度。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `progress`: 进度回调。
/// - `completed_count`: 已完成数。
/// - `total_count`: 总数。
/// - `completed_bytes`: 已完成字节数。
/// - `total_bytes`: 总字节数。
/// - `current_file`: 当前文件。
fn report_asset_progress(
  progress: &mut impl FnMut(&AssemblyProgress),
  completed_count: usize,
  total_count: usize,
  completed_bytes: u64,
  total_bytes: u64,
  current_file: &str,
) {
  progress(&AssemblyProgress {
    completed_count,
    total_count,
    completed_bytes,
    total_bytes,
    current_file: Some(current_file.to_string()),
  });
}

/// 组装并校验单个 patch 资源。
///
/// @since Beta v0.12.4
///
/// # 参数
/// - `asset`: 资源。
/// - `patch`: patch 元数据。
/// - `download`: patch 下载项。
/// - `game_root`: 游戏根目录。
/// - `cache_root`: 缓存根目录。
/// - `staging_root`: staging 根目录。
/// - `canceled`: 取消标志。
/// - `telemetry`: 组装遥测。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_patch_asset(
  asset: &PlanAsset,
  patch: &PlanPatch,
  download: &super::planner::PlanDownload,
  game_root: &Path,
  cache_root: &Path,
  staging_root: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  assemble_patch_asset_with_source_error(
    asset,
    patch,
    download,
    game_root,
    cache_root,
    staging_root,
    canceled,
    telemetry,
  )
  .map_err(AssetAssemblyError::into_message)
}

fn assemble_patch_asset_with_source_error(
  asset: &PlanAsset,
  patch: &PlanPatch,
  download: &super::planner::PlanDownload,
  game_root: &Path,
  cache_root: &Path,
  staging_root: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), AssetAssemblyError> {
  if !asset.chunks.is_empty() {
    return Err(AssetAssemblyError::other(format!("patch 资源不能包含 chunk：{}", asset.name)));
  }
  if patch.range_length == 0
    || patch
      .range_start
      .checked_add(patch.range_length)
      .is_none_or(|end| end > download.compressed_size)
  {
    return Err(AssetAssemblyError::other(format!("patch 范围超出差分容器：{}", asset.name)));
  }
  if !cached_chunk_matches(cache_root, download) {
    return Err(AssetAssemblyError::other(format!("差分容器完整性复验失败：{}", patch.id)));
  }
  let output = prepare_manifest_output_file(staging_root, &asset.name)?;
  let partial = partial_path(&output)?;
  remove_stale_partial(&partial)?;
  remove_stale_output(&output)?;
  let result = (|| {
    if patch.original_size == 0 {
      if patch.range_length != asset.size {
        return Err(AssetAssemblyError::other(format!(
          "新增 patch 范围与目标大小不一致：{}",
          asset.name
        )));
      }
      copy_container_range(cache_root, download, patch, &partial, canceled, telemetry)?;
    } else {
      apply_hdiff_patch(
        asset, patch, download, game_root, cache_root, &partial, canceled, telemetry,
      )?;
    }
    finalize_staging_file(&partial, &output, asset, canceled, telemetry)?;
    Ok(())
  })();
  if result.is_err() {
    let _ = fs::remove_file(&partial);
  }
  result
}

/// 将差分容器中指定范围复制到临时文件。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `cache_root`: 缓存根目录。
/// - `download`: patch 下载项。
/// - `patch`: patch 元数据。
/// - `output`: 输出文件。
/// - `canceled`: 取消标志。
/// - `telemetry`: 组装遥测。
///
/// # 返回
/// - `Ok(())`: 复制成功。
/// - `Err(String)`: 复制失败的错误描述。
fn copy_container_range(
  cache_root: &Path,
  download: &super::planner::PlanDownload,
  patch: &PlanPatch,
  output: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  let container = cache_root.join(&download.cache_key);
  let mut source =
    File::open(&container).map_err(|error| format!("打开差分容器失败：{}：{error}", patch.id))?;
  source
    .seek(SeekFrom::Start(patch.range_start))
    .map_err(|error| format!("定位差分范围失败：{}：{error}", patch.id))?;
  let create_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
  let target_result = OpenOptions::new().create_new(true).write(true).open(output);
  if let Some(create_stage) = create_stage {
    create_stage.finish(0);
  }
  let mut target = target_result.map_err(|error| format!("创建 patch 临时文件失败：{error}"))?;
  let mut remaining = patch.range_length;
  let mut buffer = [0_u8; COPY_BUFFER_SIZE];
  while remaining > 0 {
    check_canceled(canceled)?;
    let maximum = usize::try_from(remaining.min(buffer.len() as u64))
      .map_err(|_| format!("patch 范围无法表示：{}", patch.id))?;
    let read = source
      .read(&mut buffer[..maximum])
      .map_err(|error| format!("读取差分范围失败：{}：{error}", patch.id))?;
    if read == 0 {
      return Err(format!("差分范围小于计划长度：{}", patch.id));
    }
    let live_write = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let write_result = target.write_all(&buffer[..read]);
    if let Some(live_write) = live_write {
      live_write.finish(write_result.as_ref().map_or(0, |_| read as u64));
    }
    write_result.map_err(|error| format!("写入 patch 临时文件失败：{error}"))?;
    remaining -= read as u64;
  }
  target.sync_all().map_err(|error| format!("同步 patch 临时文件失败：{error}"))
}

/// 使用 HDiffPatch 将原文件与差分合成为目标文件。
///
/// @since Beta v0.12.4
///
/// # 参数
/// - `asset`: 资源。
/// - `patch`: patch 元数据。
/// - `download`: patch 下载项。
/// - `game_root`: 游戏根目录。
/// - `cache_root`: 缓存根目录。
/// - `output`: 输出文件。
/// - `canceled`: 取消标志。
/// - `telemetry`: 组装遥测。
///
/// # 返回
/// - `Ok(())`: 合成成功。
/// - `Err(String)`: 合成失败的错误描述。
fn apply_hdiff_patch(
  asset: &PlanAsset,
  patch: &PlanPatch,
  download: &super::planner::PlanDownload,
  game_root: &Path,
  cache_root: &Path,
  output: &Path,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), AssetAssemblyError> {
  #[cfg(not(windows))]
  {
    let _ = (asset, patch, download, game_root, cache_root, output, canceled, telemetry);
    return Err(AssetAssemblyError::other(format!("修改型 patch 仅支持 Windows：{}", asset.name)));
  }
  #[cfg(windows)]
  {
    check_canceled(canceled)?;
    if patch.original_size == 0 || patch.original_md5.len() != 32 {
      return Err(AssetAssemblyError::other(format!(
        "修改型 patch 原文件元数据无效：{}",
        asset.name
      )));
    }
    let source_path = resolve_optional_manifest_file(game_root, &patch.original_name)
      .map_err(AssetAssemblyError::other)?
      .ok_or_else(|| {
        AssetAssemblyError::source(
          AssetFallbackReason::SourceMissing,
          format!("打开修改型 patch 原文件失败：{}：文件不存在", patch.original_name),
        )
      })?;
    let source_len = fs::metadata(&source_path)
      .map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
          AssetAssemblyError::source(
            AssetFallbackReason::SourceMissing,
            format!("读取修改型 patch 原文件失败：{}：文件不存在", patch.original_name),
          )
        } else {
          AssetAssemblyError::other(format!(
            "读取修改型 patch 原文件失败：{}：{error}",
            patch.original_name
          ))
        }
      })?
      .len();
    if source_len != patch.original_size {
      return Err(AssetAssemblyError::source(
        AssetFallbackReason::SourceMismatch,
        format!(
          "修改型 patch 原文件长度校验失败：{}（实际 {source_len}，预期 {}）",
          patch.original_name, patch.original_size
        ),
      ));
    }
    let mut source = File::open(&source_path).map_err(|error| {
      if error.kind() == std::io::ErrorKind::NotFound {
        AssetAssemblyError::source(
          AssetFallbackReason::SourceMissing,
          format!("打开修改型 patch 原文件失败：{}：文件不存在", patch.original_name),
        )
      } else {
        AssetAssemblyError::other(format!(
          "打开修改型 patch 原文件失败：{}：{error}",
          patch.original_name
        ))
      }
    })?;
    let actual_md5 = hash_source_file(&mut source, patch.original_size, canceled)?;
    if !actual_md5.eq_ignore_ascii_case(&patch.original_md5) {
      return Err(AssetAssemblyError::Source {
        reason: AssetFallbackReason::SourceMismatch,
        message: format!("修改型 patch 原文件 MD5 校验失败：{}", patch.original_name),
        actual_md5: Some(actual_md5),
      });
    }
    source
      .seek(SeekFrom::Start(0))
      .map_err(|error| format!("定位修改型 patch 原文件失败：{}：{error}", patch.original_name))?;
    let container = File::open(cache_root.join(&download.cache_key))
      .map_err(|error| format!("打开差分容器失败：{}：{error}", patch.id))?;
    let create_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let target_result = OpenOptions::new().create_new(true).read(true).write(true).open(output);
    if let Some(create_stage) = create_stage {
      create_stage.finish(0);
    }
    let target = target_result.map_err(|error| format!("创建 patch 临时文件失败：{error}"))?;
    let resize_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let resize_result = target.set_len(asset.size);
    if let Some(resize_stage) = resize_stage {
      resize_stage.finish(0);
    }
    resize_result
      .map_err(|error| format!("设置 patch 临时文件长度失败：{}：{error}", asset.name))?;
    let write_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let patch_result = super::hpatch::patch_zstd(
      &source,
      patch.original_size,
      &container,
      patch.range_start,
      patch.range_length,
      &target,
      asset.size,
    );
    if let Some(write_stage) = write_stage {
      write_stage.finish(patch_result.as_ref().map_or(0, |_| asset.size));
    }
    patch_result?;
    target.sync_all().map_err(|error| format!("同步 patch 临时文件失败：{error}"))?;
    Ok(())
  }
}

/// 校验临时文件长度与 MD5 后原子提交为 staging 资源。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `partial`: 临时文件。
/// - `output`: 目标文件。
/// - `asset`: 资源。
/// - `canceled`: 取消标志。
/// - `telemetry`: 组装遥测。
///
/// # 返回
/// - `Ok(())`: 提交成功。
/// - `Err(String)`: 校验或提交失败的错误描述。
fn finalize_staging_file(
  partial: &Path,
  output: &Path,
  asset: &PlanAsset,
  canceled: &AtomicBool,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  let mut file = OpenOptions::new()
    .read(true)
    .open(partial)
    .map_err(|error| format!("打开资源临时文件失败：{}：{error}", asset.name))?;
  let output_size = file
    .metadata()
    .map_err(|error| format!("读取资源临时文件长度失败：{}：{error}", asset.name))?
    .len();
  if output_size != asset.size {
    return Err(format!("资源长度校验失败：{}", asset.name));
  }
  let actual_asset_md5 = hash_exact_file(&mut file, asset.size, canceled)?;
  if !actual_asset_md5.eq_ignore_ascii_case(&asset.md5) {
    return Err(format!("资源 MD5 校验失败：{}", asset.name));
  }
  drop(file);
  let rename_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
  let rename_result = fs::rename(partial, output);
  if let Some(rename_stage) = rename_stage {
    rename_stage.finish(0);
  }
  rename_result.map_err(|error| format!("提交 staging 资源失败：{}：{error}", asset.name))
}

/// 校验资源 chunk 布局与下载元数据一致性。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `asset`: 资源。
/// - `downloads`: 下载查找表。
///
/// # 返回
/// - `Ok(())`: 布局合法。
/// - `Err(String)`: 布局非法的错误描述。
fn validate_asset_layout<L: DownloadLookup>(
  asset: &PlanAsset,
  downloads: &L,
) -> Result<(), String> {
  if asset.patch.is_some() {
    return Err(format!("manifest-diff 资源不能包含 patch：{}", asset.name));
  }
  let mut chunks = asset.chunks.iter().collect::<Vec<_>>();
  chunks.sort_by_key(|chunk| chunk.target_offset);
  let mut previous_end = 0_u64;
  for chunk in &chunks {
    let end = chunk
      .target_offset
      .checked_add(chunk.decompressed_size)
      .ok_or_else(|| format!("资源 chunk 目标范围溢出：{}", asset.name))?;
    if chunk.target_offset < previous_end {
      return Err(format!("资源 chunk 布局重叠：{}", asset.name));
    }
    if end > asset.size {
      return Err(format!("资源 chunk 超出目标文件边界：{}", asset.name));
    }
    previous_end = end;
  }
  for chunk in chunks {
    if chunk.decompressed_size == 0 || chunk.decompressed_md5.len() != 32 {
      return Err(format!("资源 chunk 元数据无效：{}", asset.name));
    }
    if chunk.reuse.is_none() {
      let download = downloads
        .get(chunk.id.as_str())
        .ok_or_else(|| format!("资源 chunk 缺少下载缓存：{}", chunk.id))?;
      if download.compressed_size != chunk.compressed_size
        || download.decompressed_size != chunk.decompressed_size
      {
        return Err(format!("资源 chunk 下载元数据不一致：{}", chunk.id));
      }
    }
  }
  Ok(())
}

/// 组装单个资源。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `asset`: 资源。
/// - `downloads`: 下载查找表。
/// - `game_root`: 游戏根目录。
/// - `cache_root`: 缓存根目录。
/// - `staging_root`: staging 根目录。
/// - `canceled`: 取消标志。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_asset<L: DownloadLookup>(
  asset: &PlanAsset,
  downloads: &L,
  game_root: &Path,
  cache_root: &Path,
  staging_root: &Path,
  canceled: &AtomicBool,
) -> Result<(), String> {
  assemble_asset_with_timing(
    asset,
    downloads,
    game_root,
    cache_root,
    cache_root,
    None,
    staging_root,
    canceled,
    None,
    None,
  )
  .map_err(AssetAssemblyError::into_message)
}

/// 组装单个资源并记录计时。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `asset`: 资源。
/// - `downloads`: 下载查找表。
/// - `game_root`: 游戏根目录。
/// - `cache_root`: 缓存根目录。
/// - `shared_cache_root`: 共享缓存根目录。
/// - `spool_root`: spool 根目录。
/// - `staging_root`: staging 根目录。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_asset_with_timing<L: DownloadLookup>(
  asset: &PlanAsset,
  downloads: &L,
  game_root: &Path,
  cache_root: &Path,
  shared_cache_root: &Path,
  spool_root: Option<&Path>,
  staging_root: &Path,
  canceled: &AtomicBool,
  mut timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), AssetAssemblyError> {
  let prepare_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
  let output = prepare_manifest_output_file(staging_root, &asset.name)?;
  let partial = partial_path(&output)?;
  remove_stale_partial(&partial)?;
  remove_stale_output(&output)?;
  if let Some(prepare_stage) = prepare_stage {
    prepare_stage.finish(0);
  }

  let result = (|| {
    let create_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let file_result = OpenOptions::new().create_new(true).read(true).write(true).open(&partial);
    if let Some(create_stage) = create_stage {
      create_stage.finish(0);
    }
    let mut file =
      file_result.map_err(|error| format!("创建资源临时文件失败：{}：{error}", asset.name))?;
    let resize_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let resize_result = file.set_len(asset.size);
    if let Some(resize_stage) = resize_stage {
      resize_stage.finish(0);
    }
    resize_result.map_err(|error| format!("设置资源临时文件长度失败：{}：{error}", asset.name))?;
    let mut chunks = asset.chunks.iter().collect::<Vec<_>>();
    chunks.sort_by_key(|chunk| chunk.target_offset);
    for chunk in chunks {
      check_canceled(canceled)?;
      file
        .seek(SeekFrom::Start(chunk.target_offset))
        .map_err(|error| format!("定位资源 chunk 失败：{}：{error}", asset.name))?;
      if let Some(reuse) = &chunk.reuse {
        write_reused_chunk_with_timing(
          &mut file,
          chunk,
          game_root,
          &reuse.asset_name,
          reuse.source_offset,
          canceled,
          timing.as_deref_mut(),
          telemetry,
        )?;
      } else {
        let download = downloads
          .get(chunk.id.as_str())
          .ok_or_else(|| format!("资源 chunk 缺少下载缓存：{}", chunk.id))?;
        write_downloaded_chunk_with_timing(
          &mut file,
          chunk,
          cache_root,
          shared_cache_root,
          spool_root,
          download,
          canceled,
          timing.as_deref_mut(),
          telemetry,
        )?;
      }
    }
    let output_size = file
      .metadata()
      .map_err(|error| format!("读取资源临时文件长度失败：{}：{error}", asset.name))?
      .len();
    if output_size != asset.size {
      return Err(AssetAssemblyError::other(format!("资源长度校验失败：{}", asset.name)));
    }
    file
      .seek(SeekFrom::Start(0))
      .map_err(|error| format!("定位资源临时文件失败：{}：{error}", asset.name))?;
    let actual_asset_md5 = hash_exact_file_with_timing(
      &mut file,
      asset.size,
      canceled,
      timing.as_deref_mut(),
      telemetry,
    )?;
    if !actual_asset_md5.eq_ignore_ascii_case(&asset.md5) {
      return Err(AssetAssemblyError::other(format!("资源 MD5 校验失败：{}", asset.name)));
    }
    check_canceled(canceled)?;
    sync_staging_file(&file, asset.size, timing.as_deref_mut(), telemetry)
      .map_err(|error| format!("同步资源临时文件失败：{}：{error}", asset.name))?;
    drop(file);
    let rename_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let rename_result = fs::rename(&partial, &output);
    if let Some(rename_stage) = rename_stage {
      rename_stage.finish(0);
    }
    rename_result.map_err(|error| format!("提交 staging 资源失败：{}：{error}", asset.name))?;
    Ok(())
  })();
  if result.is_err() {
    let _ = fs::remove_file(&partial);
  }
  result
}

/// 组装资源，主路径失败时回退到共享缓存或 spool。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `asset`: 资源。
/// - `downloads`: 下载查找表。
/// - `game_root`: 游戏根目录。
/// - `cache_root`: 主缓存根目录。
/// - `shared_cache_root`: 共享缓存根目录。
/// - `spool_root`: spool 根目录。
/// - `staging_root`: staging 根目录。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 组装成功。
/// - `Err(String)`: 组装失败的错误描述。
fn assemble_asset_with_fallback_with_timing<L: DownloadLookup>(
  asset: &PlanAsset,
  downloads: &L,
  game_root: &Path,
  shared_cache_root: &Path,
  spool_root: &Path,
  staging_root: &Path,
  canceled: &AtomicBool,
  mut timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  let selected_root = asset.chunks.iter().filter(|chunk| chunk.reuse.is_none()).try_fold(
    None::<&Path>,
    |selected, chunk| {
      let download = downloads
        .get(chunk.id.as_str())
        .ok_or_else(|| format!("资源 chunk 缺少下载缓存：{}", chunk.id))?;
      let root = if cached_chunk_matches(shared_cache_root, download) {
        shared_cache_root
      } else if cached_chunk_matches(spool_root, download) {
        spool_root
      } else {
        let shared_meta = fs::symlink_metadata(shared_cache_root.join(&download.cache_key)).ok();
        let spool_meta = fs::symlink_metadata(spool_root.join(&download.cache_key)).ok();
        log::warn!(
          "[game-install] 组装缓存复验失败：chunk={} key={} shared={:?} spool={:?}",
          chunk.id,
          download.cache_key,
          shared_meta.as_ref().map(|m| (m.len(), m.is_file())),
          spool_meta.as_ref().map(|m| (m.len(), m.is_file())),
        );
        invalidate_cached_download(shared_cache_root, download);
        invalidate_cached_download(spool_root, download);
        return Err(format!("{RESOURCE_CHUNK_INTEGRITY_ERROR_PREFIX}{}", chunk.id));
      };
      match selected {
        None => Ok(Some(root)),
        Some(current) if current == root => Ok(Some(current)),
        Some(_) => Ok(None),
      }
    },
  )?;
  if let Some(root) = selected_root {
    return assemble_asset_with_timing(
      asset,
      downloads,
      game_root,
      root,
      shared_cache_root,
      Some(spool_root),
      staging_root,
      canceled,
      timing,
      telemetry,
    )
    .map_err(AssetAssemblyError::into_message);
  }

  let prepare_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
  let output = prepare_manifest_output_file(staging_root, &asset.name)?;
  let partial = partial_path(&output)?;
  remove_stale_partial(&partial)?;
  remove_stale_output(&output)?;
  if let Some(prepare_stage) = prepare_stage {
    prepare_stage.finish(0);
  }
  let result = (|| {
    let create_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let file_result = OpenOptions::new().create_new(true).read(true).write(true).open(&partial);
    if let Some(create_stage) = create_stage {
      create_stage.finish(0);
    }
    let mut file =
      file_result.map_err(|error| format!("创建资源临时文件失败：{}：{error}", asset.name))?;
    let resize_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
    let resize_result = file.set_len(asset.size);
    if let Some(resize_stage) = resize_stage {
      resize_stage.finish(0);
    }
    resize_result.map_err(|error| format!("设置资源临时文件长度失败：{}：{error}", asset.name))?;
    let mut chunks = asset.chunks.iter().collect::<Vec<_>>();
    chunks.sort_by_key(|chunk| chunk.target_offset);
    for chunk in chunks {
      check_canceled(canceled)?;
      file
        .seek(SeekFrom::Start(chunk.target_offset))
        .map_err(|error| format!("定位资源 chunk 失败：{}：{error}", asset.name))?;
      let download = downloads
        .get(chunk.id.as_str())
        .ok_or_else(|| format!("资源 chunk 缺少下载缓存：{}", chunk.id))?;
      let root = if cached_chunk_matches(shared_cache_root, download) {
        shared_cache_root
      } else {
        spool_root
      };
      write_downloaded_chunk_with_timing(
        &mut file,
        chunk,
        root,
        shared_cache_root,
        Some(spool_root),
        download,
        canceled,
        timing.as_deref_mut(),
        telemetry,
      )?;
    }
    finalize_open_asset_with_timing(
      file,
      &partial,
      &output,
      asset,
      canceled,
      timing.as_deref_mut(),
      telemetry,
    )
  })();
  if result.is_err() {
    let _ = fs::remove_file(&partial);
  }
  result
}

/// 校验并提交已打开的资源临时文件。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `file`: 已打开文件。
/// - `output`: 目标文件。
/// - `asset`: 资源。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 提交成功。
/// - `Err(String)`: 校验或提交失败的错误描述。
fn finalize_open_asset_with_timing(
  mut file: File,
  partial: &Path,
  output: &Path,
  asset: &PlanAsset,
  canceled: &AtomicBool,
  mut timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  file
    .seek(SeekFrom::Start(0))
    .map_err(|error| format!("定位资源临时文件失败：{}：{error}", asset.name))?;
  let actual =
    hash_exact_file_with_timing(&mut file, asset.size, canceled, timing.as_deref_mut(), telemetry)?;
  if !actual.eq_ignore_ascii_case(&asset.md5) {
    return Err(format!("资源 MD5 校验失败：{}", asset.name));
  }
  sync_staging_file(&file, asset.size, timing.as_deref_mut(), telemetry)
    .map_err(|error| format!("同步资源临时文件失败：{}：{error}", asset.name))?;
  drop(file);
  let rename_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
  let rename_result = fs::rename(partial, output);
  if let Some(rename_stage) = rename_stage {
    rename_stage.finish(0);
  }
  rename_result.map_err(|error| format!("提交 staging 资源失败：{}：{error}", asset.name))
}

/// 校验 staging 资源文件的大小与 MD5。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `path`: 资源文件路径。
/// - `asset`: 资源。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(bool)`: 是否校验通过。
/// - `Err(String)`: 读取失败的错误描述。
fn verified_asset_file_with_timing(
  path: &Path,
  asset: &PlanAsset,
  canceled: &AtomicBool,
  timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<bool, String> {
  let open_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Read));
  let file_result = File::open(path);
  if let Some(open_stage) = open_stage {
    open_stage.finish(0);
  }
  let mut file =
    file_result.map_err(|error| format!("打开已组装资源失败：{}：{error}", asset.name))?;
  if file.metadata().map_err(|error| format!("读取已组装资源失败：{}：{error}", asset.name))?.len()
    != asset.size
  {
    return Ok(false);
  }
  Ok(
    hash_exact_file_with_timing(&mut file, asset.size, canceled, timing, telemetry)?
      .eq_ignore_ascii_case(&asset.md5),
  )
}

#[derive(Default)]
struct ZstdReadTiming {
  micros: u64,
  bytes: u64,
  attempted: bool,
}

impl ZstdReadTiming {
  /// 记录一次 zstd 解码读取。
  ///
  /// @since Beta v0.12.3
  ///
  /// # 参数
  /// - `elapsed_micros`: 耗时微秒。
  /// - `bytes`: 字节数。
  fn record(&mut self, elapsed_micros: u64, bytes: u64) {
    self.attempted = true;
    self.micros = self.micros.saturating_add(elapsed_micros);
    self.bytes = self.bytes.saturating_add(bytes);
  }
}

/// 将下载完成的 chunk 校验、解压并写入 staging 输出文件。
///
/// 先从主缓存、共享缓存与可选 spool 中定位可用的下载缓存；命中后按
/// `download.encoding` 选择原始读取或 Zstandard 解压，写入 `output` 并累计
/// 装配耗时与实时遥测。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `output`: 待写入的 staging 输出文件。
/// - `chunk`: 当前待装配的 chunk 描述。
/// - `cache_root`: 主下载缓存目录。
/// - `shared_cache_root`: 共享下载缓存目录。
/// - `spool_root`: 可选的 spool 缓存目录。
/// - `download`: 该 chunk 对应的下载计划与编码信息。
/// - `canceled`: 取消标志，用于在装配过程中响应取消。
/// - `timing`: 可选的装配耗时统计，函数返回后仍可读取累计结果。
/// - `telemetry`: 可选的实时阶段遥测。
///
/// # 返回
/// - `Ok(())`: chunk 已成功写入并校验。
/// - `Err(String)`: 缓存缺失、取消或读写校验失败的错误描述。
fn write_downloaded_chunk_with_timing(
  output: &mut File,
  chunk: &PlanChunk,
  cache_root: &Path,
  shared_cache_root: &Path,
  spool_root: Option<&Path>,
  download: &super::planner::PlanDownload,
  canceled: &AtomicBool,
  mut timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), String> {
  check_canceled(canceled)?;
  let open_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Read));
  let mut root = cache_root;
  if cached_chunk_matches(root, download) {
    // 主根分片可用。
  } else if root != shared_cache_root && cached_chunk_matches(shared_cache_root, download) {
    // 主根的分片在组装前被释放/删除，但共享缓存仍有有效副本：
    // 直接回退使用共享缓存，避免整个安装因单个分片缺失而失败。
    log::warn!(
      "[game-install] 组装回退共享缓存：chunk={} key={} root={} shared={}",
      chunk.id,
      download.cache_key,
      root.display(),
      shared_cache_root.display(),
    );
    root = shared_cache_root;
  } else if let Some(spool) = spool_root.filter(|spool| {
    *spool != cache_root && *spool != shared_cache_root && cached_chunk_matches(spool, download)
  }) {
    log::warn!(
      "[game-install] 组装回退 spool：chunk={} key={} root={} spool={}",
      chunk.id,
      download.cache_key,
      root.display(),
      spool.display(),
    );
    root = spool;
  } else {
    let path = root.join(&download.cache_key);
    let shared_path = shared_cache_root.join(&download.cache_key);
    let spool_path = spool_root.map(|spool| spool.join(&download.cache_key));
    log::warn!(
      "[game-install] 组装写盘缓存复验失败：chunk={} key={} root={} path_len={:?} shared_len={:?} spool_len={:?}",
      chunk.id,
      download.cache_key,
      root.display(),
      fs::symlink_metadata(&path).ok().map(|m| m.len()),
      fs::symlink_metadata(&shared_path).ok().map(|m| m.len()),
      spool_path.as_ref().and_then(|value| fs::symlink_metadata(value).ok().map(|m| m.len())),
    );
    invalidate_cached_download(cache_root, download);
    if shared_cache_root != cache_root {
      invalidate_cached_download(shared_cache_root, download);
    }
    if let Some(spool) = spool_root
      && spool != cache_root
      && spool != shared_cache_root
    {
      invalidate_cached_download(spool, download);
    }
    return Err(format!("{DOWNLOAD_CACHE_INTEGRITY_ERROR_PREFIX}{}", chunk.id));
  }
  let path = root.join(&download.cache_key);
  let file_result = File::open(&path);
  if let Some(open_stage) = open_stage {
    open_stage.finish(0);
  }
  let file = file_result.map_err(|error| format!("打开下载缓存失败：{}：{error}", chunk.id))?;
  match download.encoding {
    PayloadEncoding::Raw => {
      if download.compressed_size != download.decompressed_size {
        return Err(format!("Raw 下载缓存大小不一致：{}", chunk.id));
      }
      let mut reader = BufReader::new(file);
      write_exact_chunk_with_timing(
        output,
        chunk,
        &mut reader,
        canceled,
        timing.as_deref_mut(),
        None,
        telemetry,
        None,
      )
      .map_err(AssetAssemblyError::into_message)?;
    }
    PayloadEncoding::Zstd => {
      let mut reader = zstd::stream::read::Decoder::with_buffer(BufReader::new(file))
        .map_err(|error| format!("打开 zstd 下载缓存失败：{}：{error}", chunk.id))?;
      let timing_enabled = timing.is_some();
      let mut zstd_timing = ZstdReadTiming::default();
      let result = write_exact_chunk_with_timing(
        output,
        chunk,
        &mut reader,
        canceled,
        timing.as_deref_mut(),
        timing_enabled.then_some(&mut zstd_timing),
        telemetry,
        None,
      );
      let result = match result {
        Err(error) => Err(error.into_message()),
        Ok(()) => {
          let mut extra = [0_u8; 1];
          let live_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Read));
          let (read_result, elapsed_micros) = if timing_enabled {
            let started_at = Instant::now();
            let read_result = reader.read(&mut extra);
            (read_result, duration_micros(started_at.elapsed()))
          } else {
            (reader.read(&mut extra), 0)
          };
          if let Some(live_stage) = live_stage {
            live_stage.finish(read_result.as_ref().map_or(0, |read| *read as u64));
          }
          if timing_enabled {
            zstd_timing.record(elapsed_micros, read_result.as_ref().map_or(0, |read| *read as u64));
          }
          read_result
            .map_err(|error| format!("读取 zstd 下载缓存失败：{}：{error}", chunk.id))
            .and_then(|read| {
              if read != 0 {
                Err(format!("zstd 下载缓存解压后超出计划大小：{}", chunk.id))
              } else {
                Ok(())
              }
            })
        }
      };
      if zstd_timing.attempted {
        if let Some(timing) = timing.as_deref_mut() {
          timing.record_zstd_decode_read(zstd_timing.micros, zstd_timing.bytes);
        }
      }
      result?;
    }
  }
  Ok(())
}

/// 将已有游戏文件中的 chunk 区间写入 staging 输出。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `output`: 目标输出文件。
/// - `chunk`: chunk 描述。
/// - `game_root`: 游戏根目录。
/// - `asset_name`: 资源名。
/// - `source_offset`: 源文件偏移。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 写入成功。
/// - `Err(String)`: 读取或写入失败的错误描述。
fn write_reused_chunk_with_timing(
  output: &mut File,
  chunk: &PlanChunk,
  game_root: &Path,
  asset_name: &str,
  source_offset: u64,
  canceled: &AtomicBool,
  timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<(), AssetAssemblyError> {
  let open_stage = telemetry.map(|value| value.begin(AssemblyLiveStage::Read));
  let path = resolve_optional_manifest_file(game_root, asset_name)
    .map_err(AssetAssemblyError::other)?
    .ok_or_else(|| {
      AssetAssemblyError::source(
        AssetFallbackReason::SourceMissing,
        format!("复用 chunk 源文件不存在：{}", asset_name),
      )
    })?;
  let source_end = source_offset
    .checked_add(chunk.decompressed_size)
    .ok_or_else(|| AssetAssemblyError::other(format!("复用 chunk 源范围溢出：{}", chunk.id)))?;
  let metadata = fs::metadata(&path).map_err(|error| {
    if error.kind() == std::io::ErrorKind::NotFound {
      AssetAssemblyError::source(
        AssetFallbackReason::SourceMissing,
        format!("读取复用 chunk 源文件失败：{}：文件不存在", chunk.id),
      )
    } else {
      AssetAssemblyError::other(format!("读取复用 chunk 源文件失败：{}：{error}", chunk.id))
    }
  })?;
  if metadata.len() < source_end {
    return Err(AssetAssemblyError::source(
      AssetFallbackReason::ReuseChunkMismatch,
      format!("复用 chunk 源文件范围不足：{}", chunk.id),
    ));
  }
  let mut file = File::open(&path).map_err(|error| {
    if error.kind() == std::io::ErrorKind::NotFound {
      AssetAssemblyError::source(
        AssetFallbackReason::SourceMissing,
        format!("打开复用 chunk 源文件失败：{}：文件不存在", chunk.id),
      )
    } else {
      AssetAssemblyError::other(format!("打开复用 chunk 源文件失败：{}：{error}", chunk.id))
    }
  })?;
  file.seek(SeekFrom::Start(source_offset)).map_err(|error| {
    AssetAssemblyError::other(format!("定位复用 chunk 源文件失败：{}：{error}", chunk.id))
  })?;
  if let Some(open_stage) = open_stage {
    open_stage.finish(0);
  }
  let mut reader = BufReader::new(file);
  write_exact_chunk_with_timing(
    output,
    chunk,
    &mut reader,
    canceled,
    timing,
    None,
    telemetry,
    Some(AssetFallbackReason::ReuseChunkMismatch),
  )
}

/// 按计划大小精确读取并写入 chunk，同时校验 MD5。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `output`: 目标输出文件。
/// - `chunk`: chunk 描述。
/// - `reader`: 输入读取器。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
/// - `zstd_timing`: 可选 zstd 计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 写入成功。
/// - `Err(String)`: 读取或写入失败的错误描述。
fn write_exact_chunk_with_timing<R: Read>(
  output: &mut File,
  chunk: &PlanChunk,
  reader: &mut R,
  canceled: &AtomicBool,
  mut timing: Option<&mut AssemblyTiming>,
  mut zstd_timing: Option<&mut ZstdReadTiming>,
  telemetry: Option<&AssemblyTelemetry>,
  source_failure: Option<AssetFallbackReason>,
) -> Result<(), AssetAssemblyError> {
  let mut remaining = chunk.decompressed_size;
  let mut chunk_hasher = Md5::new();
  let mut buffer = [0_u8; COPY_BUFFER_SIZE];
  let mut md5_micros = 0_u64;
  let mut md5_bytes = 0_u64;
  let mut md5_attempted = false;
  let result = (|| {
    while remaining > 0 {
      check_canceled(canceled)?;
      let maximum = usize::try_from(remaining.min(buffer.len() as u64))
        .map_err(|_| format!("资源 chunk 大小无法表示：{}", chunk.id))?;
      let read_started_at = zstd_timing.as_ref().map(|_| Instant::now());
      let live_read = telemetry.map(|value| value.begin(AssemblyLiveStage::Read));
      let read_result = reader.read(&mut buffer[..maximum]);
      if let Some(live_read) = live_read {
        live_read.finish(read_result.as_ref().map_or(0, |read| *read as u64));
      }
      if let (Some(started_at), Some(zstd_timing)) = (read_started_at, zstd_timing.as_deref_mut()) {
        zstd_timing.record(
          duration_micros(started_at.elapsed()),
          read_result.as_ref().map_or(0, |read| *read as u64),
        );
      }
      let read =
        read_result.map_err(|error| format!("读取资源 chunk 失败：{}：{error}", chunk.id))?;
      if read == 0 {
        let message = format!("资源 chunk 小于计划解压大小：{}", chunk.id);
        return Err(match source_failure {
          Some(reason) => AssetAssemblyError::source(reason, message),
          None => AssetAssemblyError::other(message),
        });
      }
      let live_write = telemetry.map(|value| value.begin(AssemblyLiveStage::Write));
      let write_result = output.write_all(&buffer[..read]);
      if let Some(live_write) = live_write {
        live_write.finish(write_result.as_ref().map_or(0, |_| read as u64));
      }
      write_result.map_err(|error| format!("写入资源 chunk 失败：{}：{error}", chunk.id))?;
      let hash_started_at = timing.as_ref().map(|_| Instant::now());
      let live_hash = telemetry.map(|value| value.begin(AssemblyLiveStage::Hash));
      md5_attempted = true;
      chunk_hasher.update(&buffer[..read]);
      if let Some(live_hash) = live_hash {
        live_hash.finish(read as u64);
      }
      if let Some(hash_started_at) = hash_started_at {
        md5_micros = md5_micros.saturating_add(duration_micros(hash_started_at.elapsed()));
      }
      md5_bytes = md5_bytes.saturating_add(read as u64);
      remaining -= read as u64;
    }
    let hash_started_at = timing.as_ref().map(|_| Instant::now());
    let live_hash = telemetry.map(|value| value.begin(AssemblyLiveStage::Hash));
    md5_attempted = true;
    let actual_md5 = hex::encode(chunk_hasher.finalize());
    if let Some(live_hash) = live_hash {
      live_hash.finish(0);
    }
    if let Some(hash_started_at) = hash_started_at {
      md5_micros = md5_micros.saturating_add(duration_micros(hash_started_at.elapsed()));
    }
    if !actual_md5.eq_ignore_ascii_case(&chunk.decompressed_md5) {
      let message = format!("资源 chunk MD5 校验失败：{}", chunk.id);
      return Err(match source_failure {
        Some(reason) => AssetAssemblyError::source(reason, message),
        None => AssetAssemblyError::other(message),
      });
    }
    Ok(())
  })();
  if md5_attempted {
    if let Some(timing) = timing.as_deref_mut() {
      timing.record_chunk_md5(md5_micros, md5_bytes);
    }
  }
  result
}

/// 计算文件前 `size` 字节的 MD5。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `file`: 文件。
/// - `size`: 哈希字节数。
/// - `canceled`: 取消标志。
///
/// # 返回
/// - `Ok(String)`: MD5 十六进制字符串。
/// - `Err(String)`: 读取失败的错误描述。
fn hash_exact_file(file: &mut File, size: u64, canceled: &AtomicBool) -> Result<String, String> {
  hash_exact_file_with_timing(file, size, canceled, None, None)
}

/// 计算 patch 原文件 MD5，并将读取期间的 EOF 视为源内容不匹配。
///
/// @since Beta v0.14.2
#[cfg(windows)]
fn hash_source_file(
  file: &mut File,
  size: u64,
  canceled: &AtomicBool,
) -> Result<String, AssetAssemblyError> {
  let mut remaining = size;
  let mut hasher = Md5::new();
  let mut buffer = [0_u8; COPY_BUFFER_SIZE];
  while remaining > 0 {
    check_canceled(canceled)?;
    let maximum = usize::try_from(remaining.min(buffer.len() as u64))
      .map_err(|_| AssetAssemblyError::other("资源源文件大小无法表示"))?;
    let read = file
      .read(&mut buffer[..maximum])
      .map_err(|error| AssetAssemblyError::other(format!("读取资源源文件失败：{error}")))?;
    if read == 0 {
      return Err(AssetAssemblyError::source(
        AssetFallbackReason::SourceMismatch,
        "资源源文件小于计划大小",
      ));
    }
    hasher.update(&buffer[..read]);
    remaining -= read as u64;
  }
  Ok(hex::encode(hasher.finalize()))
}

/// 计算文件 MD5 并记录计时。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `file`: 文件。
/// - `size`: 哈希字节数。
/// - `canceled`: 取消标志。
/// - `timing`: 可选计时。
///
/// # 返回
/// - `Ok(String)`: MD5 十六进制字符串。
/// - `Err(String)`: 读取失败的错误描述。
fn hash_exact_file_with_timing(
  file: &mut File,
  size: u64,
  canceled: &AtomicBool,
  timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> Result<String, String> {
  let mut remaining = size;
  let mut hasher = Md5::new();
  let mut buffer = [0_u8; COPY_BUFFER_SIZE];
  let mut processed_bytes = 0_u64;
  let started_at = timing.as_ref().map(|_| Instant::now());
  let live_hash = telemetry.map(|value| value.begin(AssemblyLiveStage::Hash));
  let result = (|| {
    while remaining > 0 {
      check_canceled(canceled)?;
      let maximum = usize::try_from(remaining.min(buffer.len() as u64))
        .map_err(|_| "资源文件大小无法表示".to_string())?;
      let read = file
        .read(&mut buffer[..maximum])
        .map_err(|error| format!("读取资源临时文件失败：{error}"))?;
      if read == 0 {
        return Err("资源临时文件小于计划大小".to_string());
      }
      hasher.update(&buffer[..read]);
      processed_bytes = processed_bytes.saturating_add(read as u64);
      remaining -= read as u64;
    }
    Ok(hex::encode(hasher.finalize()))
  })();
  if let (Some(started_at), Some(timing)) = (started_at, timing) {
    timing.record_asset_md5(duration_micros(started_at.elapsed()), processed_bytes);
  }
  if let Some(live_hash) = live_hash {
    live_hash.finish(processed_bytes);
  }
  result
}

/// 同步 staging 文件到稳定存储。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `file`: 文件。
/// - `bytes`: 字节数。
/// - `timing`: 可选计时。
/// - `telemetry`: 可选遥测。
///
/// # 返回
/// - `Ok(())`: 同步成功。
/// - `Err(String)`: 同步失败的错误描述。
fn sync_staging_file(
  file: &File,
  bytes: u64,
  timing: Option<&mut AssemblyTiming>,
  telemetry: Option<&AssemblyTelemetry>,
) -> std::io::Result<()> {
  let started_at = timing.as_ref().map(|_| Instant::now());
  let live_sync = telemetry.map(|value| value.begin(AssemblyLiveStage::Sync));
  let result = file.sync_all();
  if let Some(live_sync) = live_sync {
    live_sync.finish(bytes);
  }
  if let (Some(started_at), Some(timing)) = (started_at, timing) {
    timing.record_staging_file_sync(duration_micros(started_at.elapsed()), bytes);
  }
  result
}

/// 构造 staging 临时文件路径。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `output`: 目标输出路径。
///
/// # 返回
/// - `Ok(PathBuf)`: 临时文件路径。
/// - `Err(String)`: 缺少文件名或父目录的错误描述。
fn partial_path(output: &Path) -> Result<PathBuf, String> {
  let name = output.file_name().ok_or_else(|| "资源 staging 输出路径缺少文件名".to_string())?;
  let mut partial_name = name.to_os_string();
  partial_name.push(".part");
  Ok(output.with_file_name(partial_name))
}

/// 清理旧的 staging 临时文件。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `path`: 临时文件路径。
///
/// # 返回
/// - `Ok(())`: 清理完成。
/// - `Err(String)`: 清理失败的错误描述。
fn remove_stale_partial(path: &Path) -> Result<(), String> {
  match fs::remove_file(path) {
    Ok(()) => Ok(()),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(format!("清理过期资源临时文件失败：{error}")),
  }
}

/// `prepare_manifest_output_file` 已检查该路径及其父目录；仅删除受任务 staging 管控的普通文件。
fn remove_stale_output(path: &Path) -> Result<(), String> {
  match fs::remove_file(path) {
    Ok(()) => Ok(()),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
    Err(error) => Err(format!("清理过期 staging 资源失败：{error}")),
  }
}

/// 检查任务是否已取消。
///
/// @since Beta v0.12.3
///
/// # 参数
/// - `canceled`: 取消标志。
///
/// # 返回
/// - `Ok(())`: 未取消。
/// - `Err(String)`: 已取消。
fn check_canceled(canceled: &AtomicBool) -> Result<(), String> {
  if canceled.load(Ordering::Acquire) {
    Err("游戏资源组装已取消".to_string())
  } else {
    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use super::{AssemblyLiveStage, AssemblyTelemetry, AssemblyWriteProgress};
  use std::panic::{AssertUnwindSafe, catch_unwind};

  /// 不同尝试独立计数写入，所有视图仍共享同一份阶段遥测。
  /// @since Beta v0.13.0
  #[test]
  fn write_progress_isolated_while_telemetry_remains_shared() {
    let telemetry = AssemblyTelemetry::new();
    let first_progress = AssemblyWriteProgress::new();
    let second_progress = AssemblyWriteProgress::new();
    let first_view = telemetry.with_write_progress(first_progress.clone());
    let second_view = telemetry.with_write_progress(second_progress.clone());

    first_view.begin(AssemblyLiveStage::Read).finish(13);
    first_view.begin(AssemblyLiveStage::Write).finish(7);
    first_view.begin(AssemblyLiveStage::Hash).finish(17);
    first_view.begin(AssemblyLiveStage::Sync).finish(19);
    second_view.begin(AssemblyLiveStage::Write).finish(11);

    let snapshot = telemetry.snapshot();
    assert_eq!(first_progress.written_bytes(), 7);
    assert_eq!(second_progress.written_bytes(), 11);
    assert_eq!(snapshot.read_bytes, 13);
    assert_eq!(snapshot.written_bytes, 18);
    assert_eq!(snapshot.hashed_bytes, 17);
    assert_eq!(snapshot.write_operations, 2);
    assert_eq!(snapshot.sync_operations, 1);
    assert_eq!(snapshot.active_reads, 0);
    assert_eq!(snapshot.active_writes, 0);
    assert_eq!(snapshot.active_hashes, 0);
    assert_eq!(snapshot.active_syncs, 0);
  }

  /// 错误和 panic 展开后释放活跃计数，不把未完成阶段计入写入量。
  /// @since Beta v0.13.0
  #[test]
  fn stage_guards_release_active_writes_on_error_and_panic() {
    let telemetry = AssemblyTelemetry::new();
    let progress = AssemblyWriteProgress::new();
    let view = telemetry.with_write_progress(progress.clone());

    {
      let write = view.begin(AssemblyLiveStage::Write);
      let result: Result<(), &str> = Err("write failed");
      write.finish(result.as_ref().map_or(0, |_| 9));
    }
    let snapshot = telemetry.snapshot();
    assert_eq!(snapshot.active_writes, 0);
    assert_eq!(snapshot.write_operations, 1);
    assert_eq!(progress.written_bytes(), 0);

    let panic_result = catch_unwind(AssertUnwindSafe(|| {
      let _write = view.begin(AssemblyLiveStage::Write);
      panic!("simulated assembly panic");
    }));
    assert!(panic_result.is_err());

    let snapshot = telemetry.snapshot();
    assert_eq!(snapshot.active_writes, 0);
    assert_eq!(snapshot.write_operations, 1);
    assert_eq!(progress.written_bytes(), 0);
  }
}
