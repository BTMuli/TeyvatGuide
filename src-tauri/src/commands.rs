// 命令模块，负责处理命令
// @since Beta v0.14.4

use crate::utils;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Acquire;
use std::{
  collections::HashMap,
  sync::{
    Arc, LazyLock, Mutex, Weak,
    atomic::{AtomicBool, Ordering},
  },
  time::Duration,
};
#[cfg(target_os = "windows")]
use tauri::Listener;
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_sql::{DbInstances, DbPool};
use tauri_utils::config::{WebviewUrl, WindowConfig};

// 主窗口重复调用时也只注册一次启动清理。
static APP_INITIALIZED: AtomicBool = AtomicBool::new(false);

/// 为每个窗口 label 提供独立的短生命周期互斥锁。
///
/// `Weak` 让不再被使用的 label 自动释放，避免不受信任的 label 参数永久占用全局表。
static WINDOW_LABEL_LOCKS: LazyLock<Mutex<HashMap<String, Weak<tauri::async_runtime::Mutex<()>>>>> =
  LazyLock::new(|| Mutex::new(HashMap::new()));

/// 在指定窗口 label 的短生命周期互斥锁保护下执行操作。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `label`: 窗口 label。
/// - `operation`: 受锁保护的操作。
///
/// # 返回
/// 操作结果。
pub async fn with_window_label_lock<T>(
  label: &str,
  operation: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
  let lock = get_window_label_lock(label);
  let _guard = lock.lock().await;
  operation()
}

/// 取得指定窗口 label 的互斥锁，不存在时惰性创建。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `label`: 窗口 label。
///
/// # 返回
/// 该 label 对应的互斥锁。
fn get_window_label_lock(label: &str) -> Arc<tauri::async_runtime::Mutex<()>> {
  {
    let mut locks = WINDOW_LABEL_LOCKS.lock().unwrap_or_else(|error| error.into_inner());
    locks.retain(|_, lock| lock.strong_count() > 0);
    match locks.get(label).and_then(Weak::upgrade) {
      Some(lock) => lock,
      None => {
        let lock = Arc::new(tauri::async_runtime::Mutex::new(()));
        locks.insert(label.to_string(), Arc::downgrade(&lock));
        lock
      }
    }
  }
}

/// 按 label 销毁窗口并等待其实际移除。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `label`: 窗口 label。
///
/// # 返回
/// - `Ok(())`: 窗口不存在或已销毁。
/// - `Err(String)`: 销毁或等待超时的错误描述。
pub async fn destroy_window_by_label<R: Runtime>(
  app_handle: &AppHandle<R>,
  label: &str,
) -> Result<(), String> {
  let lock = get_window_label_lock(label);
  let _guard = lock.lock().await;

  let Some(window) = app_handle.get_webview_window(label) else {
    return Ok(());
  };
  window.destroy().map_err(|error| error.to_string())?;

  let app_handle = app_handle.clone();
  let label = label.to_string();
  tauri::async_runtime::spawn_blocking(move || {
    for _ in 0..500 {
      if app_handle.get_webview_window(&label).is_none() {
        return Ok(());
      }
      std::thread::sleep(Duration::from_millis(10));
    }

    Err(format!("等待窗口 {label} 销毁超时"))
  })
  .await
  .map_err(|error| error.to_string())?
}

/// 并发销毁所有子窗口。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
///
/// # 返回
/// - `Ok(())`: 全部销毁成功。
/// - `Err(String)`: 任一窗口销毁失败的错误描述。
pub async fn destroy_sub_windows<R: Runtime>(app_handle: AppHandle<R>) -> Result<(), String> {
  let mut tasks = Vec::with_capacity(crate::SUB_WINDOW_LABELS.len());
  for label in crate::SUB_WINDOW_LABELS {
    let app_handle = app_handle.clone();
    tasks.push(tauri::async_runtime::spawn(async move {
      destroy_window_by_label(&app_handle, label).await
    }));
  }
  for task in tasks {
    task.await.map_err(|error| error.to_string())??;
  }
  Ok(())
}

#[derive(Deserialize)]
pub struct SqlStatement {
  query: String,
  #[serde(default)]
  values: Vec<Value>,
}

/// 在同一 SQLite 连接中执行一组 SQL 语句。
///
/// 语句由内部迁移脚本生成，SQL 为固定模板，动态值统一走绑定参数；
/// 此处按 SQLx 0.9 的要求显式声明动态 SQL 已完成审计。
///
/// @since Beta v0.14.2
#[tauri::command]
pub async fn execute_sql_transaction(
  db_instances: tauri::State<'_, DbInstances>,
  db: String,
  statements: Vec<SqlStatement>,
) -> Result<(), String> {
  let pool = {
    let instances = db_instances.0.read().await;
    match instances.get(&db) {
      Some(DbPool::Sqlite(pool)) => pool.clone(),
      #[allow(unreachable_patterns)]
      Some(_) => return Err("仅支持 SQLite 事务".to_string()),
      None => return Err(format!("数据库尚未加载：{db}")),
    }
  };

  let mut connection = pool.acquire().await.map_err(|error| error.to_string())?;
  sqlx::query("PRAGMA busy_timeout = 5000;")
    .execute(&mut *connection)
    .await
    .map_err(|error| error.to_string())?;
  let mut transaction = connection.begin().await.map_err(|error| error.to_string())?;

  let execute_result: Result<(), String> = async {
    for statement in statements {
      let mut query = sqlx::query(sqlx::AssertSqlSafe(statement.query));
      for value in statement.values {
        query = match value {
          Value::Null => query.bind(None::<String>),
          Value::Bool(value) => query.bind(value),
          Value::Number(value) => {
            if let Some(value) = value.as_i64() {
              query.bind(value)
            } else if let Some(value) = value.as_u64() {
              query.bind(i64::try_from(value).map_err(|error| error.to_string())?)
            } else {
              query.bind(value.as_f64().ok_or_else(|| "无法解析 SQL 数字参数".to_string())?)
            }
          }
          Value::String(value) => query.bind(value),
          Value::Array(_) | Value::Object(_) => {
            return Err("SQL 参数仅支持空值、布尔值、数字与字符串".to_string());
          }
        };
      }
      query.execute(&mut *transaction).await.map_err(|error| error.to_string())?;
    }
    Ok(())
  }
  .await;

  if let Err(error) = execute_result {
    let _ = transaction.rollback().await;
    return Err(error);
  }
  transaction.commit().await.map_err(|error| error.to_string())
}

/// 读取设备标识，保留原始值以兼容已登记的游戏安装 ID。
///
/// @since Beta v0.14.4
///
/// # 返回
/// 非空设备标识。读取失败或仅含空白时返回错误，避免用空值派生安装 ID。
pub(crate) fn read_machine_uid() -> Result<String, String> {
  let id = machine_uid::get().map_err(|_| "读取设备标识失败".to_string())?;
  if id.trim().is_empty() {
    return Err("读取设备标识失败：返回值为空".to_string());
  }
  Ok(id)
}

/// 仅向主窗口提供设备标识，不可用时返回空值。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `window`: 发起调用的窗口。
///
/// # 返回
/// 主窗口取得原始设备标识，非主窗口或读取失败时返回 `None`。
#[tauri::command]
pub async fn get_machine_uid(window: WebviewWindow) -> Option<String> {
  if window.label() != "TeyvatGuide" {
    return None;
  }
  tauri::async_runtime::spawn_blocking(read_machine_uid).await.ok()?.ok()
}

/// 初始化应用，广播 `initApp` 并触发一次启动清理。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `cache_cleanup_threshold_mib`: 启动时网页磁盘缓存清理阈值，缺省为 128 MiB，`0` 表示禁用。
#[tauri::command]
pub async fn init_app(app_handle: AppHandle, cache_cleanup_threshold_mib: Option<u32>) {
  if APP_INITIALIZED.swap(true, Ordering::Relaxed) {
    return;
  }
  #[cfg(target_os = "windows")]
  {
    let cache_cleanup_threshold_mib = cache_cleanup_threshold_mib.unwrap_or(128);
    let cache_handle = app_handle.clone();
    tauri::async_runtime::spawn(async move {
      if let Err(error) = trim_app_cache(cache_handle, cache_cleanup_threshold_mib).await {
        log::warn!("[app-cache] 启动清理缓存失败：{error}");
      }
    });
    let sweep_handle = app_handle.clone();
    tauri::async_runtime::spawn_blocking(move || {
      let Ok(task_root) =
        sweep_handle.path().app_data_dir().map(|directory| directory.join("game-tasks"))
      else {
        return;
      };
      let manager = sweep_handle.state::<crate::game::package::GamePackageManager>();
      match manager.cleanup_expired_plans(&task_root) {
        Ok(summary) if summary.removed_count > 0 => {
          log::info!(
            "[game-package] 启动清理 {} 个失效未启动计划，释放 {} 字节",
            summary.removed_count,
            summary.removed_bytes
          );
        }
        Ok(_) => {}
        Err(error) => log::warn!("[game-package] 启动清理失效计划失败：{error}"),
      }
    });
    // 在广播 initApp 前注册，等主窗口完成建表和旧游戏目录迁移后再查询安装记录。
    let handle = app_handle.clone();
    app_handle.once("game-installations-ready", move |_| {
      tauri::async_runtime::spawn(async move {
        match crate::game::commands::sweep_orphan_transactions(&handle).await {
          Ok(summary) if summary.removed_count > 0 => {
            log::info!(
              "[game-package] 启动清理 {} 个无主游戏目录事务，释放 {} 字节",
              summary.removed_count,
              summary.removed_bytes
            );
          }
          Ok(_) => {}
          Err(error) => log::warn!("[game-package] 启动清理无主游戏目录事务失败：{error}"),
        }
      });
    });
  }
  #[cfg(not(target_os = "windows"))]
  let _ = cache_cleanup_threshold_mib;
  app_handle.emit("initApp", ()).unwrap();
  #[cfg(any(target_os = "windows", target_os = "linux"))]
  {
    use tauri_plugin_deep_link::DeepLinkExt;
    if let Ok(Some(urls)) = app_handle.deep_link().get_current() {
      for url in urls {
        if !crate::hutao::handle_callback(&app_handle, url.as_str()) {
          let _ = app_handle.emit("active_deep_link", url.as_str());
        }
      }
    }
  }
}

/// 解析子窗口应当锚定的目标显示器：优先跟随发起调用的窗口，其次跟随主窗口，最后回退主显示器。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `caller`: 发起调用的窗口（可选）。
///
/// # 返回
/// 匹配到的目标显示器，无法获取时返回 `None`。
pub(crate) fn resolve_anchor_monitor(
  app_handle: &AppHandle,
  caller: Option<&WebviewWindow>,
) -> Option<tauri::Monitor> {
  caller
    .and_then(|window| window.current_monitor().ok().flatten())
    .or_else(|| {
      app_handle
        .get_webview_window("TeyvatGuide")
        .and_then(|window| window.current_monitor().ok().flatten())
    })
    .or_else(|| app_handle.primary_monitor().ok().flatten())
    .or_else(|| {
      app_handle.available_monitors().ok().and_then(|monitors| monitors.into_iter().next())
    })
}

/// 规范化显示器或窗口缩放因子，异常值回退为 `1.0`。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `scale_factor`: 原始缩放因子。
///
/// # 返回
/// 有限且大于 0 的缩放因子。
fn normalize_scale_factor(scale_factor: f64) -> f64 {
  if scale_factor.is_finite() && scale_factor > 0.0 { scale_factor } else { 1.0 }
}

/// 比较两个显示器句柄是否指向同一块物理显示器。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `current`: 窗口当前所在显示器。
/// - `target`: 目标显示器。
///
/// # 返回
/// 名称、位置、尺寸与缩放因子一致时返回 `true`。
fn is_same_monitor(current: &tauri::Monitor, target: &tauri::Monitor) -> bool {
  current.name() == target.name()
    && current.position() == target.position()
    && current.size() == target.size()
    && (current.scale_factor() - target.scale_factor()).abs() < f64::EPSILON
}

/// 判断窗口当前实际归属的显示器是否已匹配目标显示器。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `window`: 待检查窗口。
/// - `target`: 目标显示器。
///
/// # 返回
/// 系统报告的当前显示器与目标一致时返回 `true`。
fn window_matches_monitor(window: &WebviewWindow, target: &tauri::Monitor) -> bool {
  window.current_monitor().ok().flatten().is_some_and(|current| is_same_monitor(&current, target))
}

/// 计算窗口在目标工作区内的居中物理坐标，超出工作区时贴齐左上边界。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `work_area_pos`: 显示器工作区左上角物理坐标。
/// - `work_area_size`: 显示器工作区物理尺寸。
/// - `outer_size`: 窗口外框物理尺寸。
///
/// # 返回
/// 居中后的窗口左上角物理坐标。
pub(crate) fn calculate_centered_position(
  work_area_pos: tauri::PhysicalPosition<i32>,
  work_area_size: tauri::PhysicalSize<u32>,
  outer_size: tauri::PhysicalSize<u32>,
) -> tauri::PhysicalPosition<i32> {
  let offset_x =
    ((i64::from(work_area_size.width) - i64::from(outer_size.width)).max(0) / 2) as i32;
  let offset_y =
    ((i64::from(work_area_size.height) - i64::from(outer_size.height)).max(0) / 2) as i32;
  tauri::PhysicalPosition::new(
    work_area_pos.x.saturating_add(offset_x),
    work_area_pos.y.saturating_add(offset_y),
  )
}

/// 计算跨屏探测阶段将窗口中心对齐目标工作区中心的物理坐标（不夹紧负偏移）。
///
/// 用于窗口受最小尺寸限制仍大于目标工作区时最大化与目标显示器的相交面积。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `work_area_pos`: 目标工作区左上角物理坐标。
/// - `work_area_size`: 目标工作区物理尺寸。
/// - `outer_size`: 窗口外框物理尺寸。
///
/// # 返回
/// 使窗口中心对齐目标工作区中心的左上角物理坐标。
#[cfg(any(not(target_os = "macos"), test))]
fn calculate_unclamped_centered_position(
  work_area_pos: tauri::PhysicalPosition<i32>,
  work_area_size: tauri::PhysicalSize<u32>,
  outer_size: tauri::PhysicalSize<u32>,
) -> tauri::PhysicalPosition<i32> {
  let offset_x = ((i64::from(work_area_size.width) - i64::from(outer_size.width)) / 2) as i32;
  let offset_y = ((i64::from(work_area_size.height) - i64::from(outer_size.height)) / 2) as i32;
  tauri::PhysicalPosition::new(
    work_area_pos.x.saturating_add(offset_x),
    work_area_pos.y.saturating_add(offset_y),
  )
}

/// 计算跨屏探测阶段用于确保窗口完整落入目标工作区的临时物理客户区尺寸。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `work_area_size`: 目标工作区物理尺寸。
/// - `target_scale`: 目标显示器缩放因子。
/// - `logical_size`: 最终目标逻辑宽高（可选）。
///
/// # 返回
/// 不超过目标工作区一半宽高的临时物理尺寸（每边至少 1 像素）。
#[cfg(any(not(target_os = "macos"), test))]
fn calculate_transfer_probe_size(
  work_area_size: tauri::PhysicalSize<u32>,
  target_scale: f64,
  logical_size: Option<(f64, f64)>,
) -> tauri::PhysicalSize<u32> {
  let max_w = (work_area_size.width / 2).max(1);
  let max_h = (work_area_size.height / 2).max(1);
  let scale = normalize_scale_factor(target_scale);
  let (desired_w, desired_h) = match logical_size {
    Some((width, height)) => {
      let target = tauri::LogicalSize::new(width, height).to_physical::<u32>(scale);
      (target.width.max(1), target.height.max(1))
    }
    None => (max_w, max_h),
  };
  tauri::PhysicalSize::new(desired_w.min(max_w).max(1), desired_h.min(max_h).max(1))
}

/// 计算窗口在目标工作区内的居中逻辑坐标，超出工作区时贴齐左上边界。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `work_area_pos`: 目标工作区左上角逻辑坐标。
/// - `work_area_size`: 目标工作区逻辑尺寸。
/// - `outer_size`: 窗口外框逻辑尺寸。
///
/// # 返回
/// 居中后的窗口左上角逻辑坐标。
#[cfg(any(target_os = "macos", test))]
fn calculate_centered_logical_position(
  work_area_pos: tauri::LogicalPosition<f64>,
  work_area_size: tauri::LogicalSize<f64>,
  outer_size: tauri::LogicalSize<f64>,
) -> tauri::LogicalPosition<f64> {
  let offset_x = ((work_area_size.width - outer_size.width).max(0.0) / 2.0).round();
  let offset_y = ((work_area_size.height - outer_size.height).max(0.0) / 2.0).round();
  tauri::LogicalPosition::new(work_area_pos.x + offset_x, work_area_pos.y + offset_y)
}

/// 计算跨屏探测阶段将窗口中心对齐目标工作区中心的逻辑坐标（不夹紧负偏移）。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `work_area_pos`: 目标工作区左上角逻辑坐标。
/// - `work_area_size`: 目标工作区逻辑尺寸。
/// - `outer_size`: 窗口外框逻辑尺寸。
///
/// # 返回
/// 使窗口中心对齐目标工作区中心的左上角逻辑坐标。
#[cfg(any(target_os = "macos", test))]
fn calculate_unclamped_centered_logical_position(
  work_area_pos: tauri::LogicalPosition<f64>,
  work_area_size: tauri::LogicalSize<f64>,
  outer_size: tauri::LogicalSize<f64>,
) -> tauri::LogicalPosition<f64> {
  let offset_x = ((work_area_size.width - outer_size.width) / 2.0).round();
  let offset_y = ((work_area_size.height - outer_size.height) / 2.0).round();
  tauri::LogicalPosition::new(work_area_pos.x + offset_x, work_area_pos.y + offset_y)
}

/// 计算跨屏探测阶段用于确保窗口完整落入目标工作区的临时逻辑客户区尺寸。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `work_area_size`: 目标工作区逻辑尺寸。
/// - `logical_size`: 最终目标逻辑宽高（可选）。
///
/// # 返回
/// 不超过目标工作区一半宽高的临时逻辑尺寸（每边至少 1 点）。
#[cfg(any(target_os = "macos", test))]
fn calculate_transfer_probe_logical_size(
  work_area_size: tauri::LogicalSize<f64>,
  logical_size: Option<(f64, f64)>,
) -> tauri::LogicalSize<f64> {
  let max_w = (work_area_size.width / 2.0).max(1.0);
  let max_h = (work_area_size.height / 2.0).max(1.0);
  let (desired_w, desired_h) = logical_size.unwrap_or((max_w, max_h));
  tauri::LogicalSize::new(desired_w.min(max_w).max(1.0), desired_h.min(max_h).max(1.0))
}

/// macOS：统一以 AppKit 逻辑坐标跨屏移动、确认归属显示器后按目标尺寸居中。
///
/// 规避 `tao 0.38.0` 在 `set_outer_position` 中按窗口当前 `backingScaleFactor` 换算物理坐标导致停留在原屏的问题。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `window`: 待定位窗口。
/// - `target_monitor`: 目标显示器。
/// - `logical_size`: 最终目标逻辑宽高（可选）。
///
/// # 返回
/// - `Ok(())`: 定位完成。
/// - `Err(String)`: 窗口位置、尺寸或缩放因子操作失败。
#[cfg(target_os = "macos")]
fn center_window_on_target_macos(
  window: &WebviewWindow,
  target_monitor: &tauri::Monitor,
  logical_size: Option<(f64, f64)>,
) -> Result<(), String> {
  let work_area = target_monitor.work_area();
  let target_scale = normalize_scale_factor(target_monitor.scale_factor());
  let work_area_pos = work_area.position.to_logical::<f64>(target_scale);
  let work_area_size = work_area.size.to_logical::<f64>(target_scale);
  if !window_matches_monitor(window, target_monitor) {
    let probe_size = calculate_transfer_probe_logical_size(work_area_size, logical_size);
    window.set_size(tauri::Size::Logical(probe_size)).map_err(|error| error.to_string())?;
    window
      .set_position(tauri::Position::Logical(work_area_pos))
      .map_err(|error| error.to_string())?;
    if !window_matches_monitor(window, target_monitor) {
      let current_scale =
        normalize_scale_factor(window.scale_factor().map_err(|error| error.to_string())?);
      let outer_size =
        window.outer_size().map_err(|error| error.to_string())?.to_logical::<f64>(current_scale);
      let probe_pos =
        calculate_unclamped_centered_logical_position(work_area_pos, work_area_size, outer_size);
      window
        .set_position(tauri::Position::Logical(probe_pos))
        .map_err(|error| error.to_string())?;
      if !window_matches_monitor(window, target_monitor) {
        log::warn!("[window] 跨屏移动后系统仍未选中目标显示器：{:?}", target_monitor.name());
      }
    }
  }
  if let Some((width, height)) = logical_size {
    window
      .set_size(tauri::Size::Logical(tauri::LogicalSize::new(width, height)))
      .map_err(|error| error.to_string())?;
  }
  let current_scale =
    normalize_scale_factor(window.scale_factor().map_err(|error| error.to_string())?);
  let outer_size =
    window.outer_size().map_err(|error| error.to_string())?.to_logical::<f64>(current_scale);
  let centered = calculate_centered_logical_position(work_area_pos, work_area_size, outer_size);
  window.set_position(tauri::Position::Logical(centered)).map_err(|error| error.to_string())
}

/// 非 macOS 平台：跨屏时先缩至目标工作区可容纳的物理探测尺寸，确认归属显示器后按目标 DPI 应用最终尺寸并居中。
///
/// 避免高缩放主屏上的大窗口移至低缩放副屏时因相交面积仍偏向主屏而沿用主屏 DPI。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `window`: 待定位窗口。
/// - `target_monitor`: 目标显示器。
/// - `logical_size`: 最终目标逻辑宽高（可选）。
///
/// # 返回
/// - `Ok(())`: 定位完成。
/// - `Err(String)`: 窗口位置或尺寸操作失败。
#[cfg(not(target_os = "macos"))]
fn center_window_on_target_physical(
  window: &WebviewWindow,
  target_monitor: &tauri::Monitor,
  logical_size: Option<(f64, f64)>,
) -> Result<(), String> {
  let work_area = target_monitor.work_area();
  let target_scale = normalize_scale_factor(target_monitor.scale_factor());
  if !window_matches_monitor(window, target_monitor) {
    let probe_size = calculate_transfer_probe_size(work_area.size, target_scale, logical_size);
    window.set_size(tauri::Size::Physical(probe_size)).map_err(|error| error.to_string())?;
    window
      .set_position(tauri::Position::Physical(work_area.position))
      .map_err(|error| error.to_string())?;
    if !window_matches_monitor(window, target_monitor) {
      let outer_size = window.outer_size().map_err(|error| error.to_string())?;
      let probe_pos =
        calculate_unclamped_centered_position(work_area.position, work_area.size, outer_size);
      window
        .set_position(tauri::Position::Physical(probe_pos))
        .map_err(|error| error.to_string())?;
      if !window_matches_monitor(window, target_monitor) {
        log::warn!("[window] 跨屏移动后系统仍未选中目标显示器：{:?}", target_monitor.name());
      }
    }
  }
  if let Some((width, height)) = logical_size {
    // 按目标显示器缩放直接计算物理尺寸，避免隐藏窗口或消息未刷新时沿用 tao 缓存的旧缩放因子。
    let target = tauri::LogicalSize::new(width, height).to_physical::<u32>(target_scale);
    let target_physical = tauri::PhysicalSize::new(target.width.max(1), target.height.max(1));
    window.set_size(tauri::Size::Physical(target_physical)).map_err(|error| error.to_string())?;
  }
  let outer_size = window.outer_size().map_err(|error| error.to_string())?;
  let centered = calculate_centered_position(work_area.position, work_area.size, outer_size);
  window.set_position(tauri::Position::Physical(centered)).map_err(|error| error.to_string())
}

/// 将窗口移动到目标显示器工作区、按该显示器 DPI 更新逻辑尺寸并居中。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `window`: 待定位的窗口。
/// - `monitor`: 目标显示器；缺省时回退 Tauri 默认居中。
/// - `logical_size`: 需要在目标显示器 DPI 下重新应用的逻辑宽高。
///
/// # 返回
/// - `Ok(())`: 定位完成。
/// - `Err(String)`: 窗口位置或尺寸设置失败的错误描述。
pub(crate) fn center_window_on_monitor(
  window: &WebviewWindow,
  monitor: Option<&tauri::Monitor>,
  logical_size: Option<(f64, f64)>,
) -> Result<(), String> {
  if let Some(target_monitor) = monitor {
    #[cfg(target_os = "macos")]
    return center_window_on_target_macos(window, target_monitor, logical_size);
    #[cfg(not(target_os = "macos"))]
    return center_window_on_target_physical(window, target_monitor, logical_size);
  }

  if let Some((width, height)) = logical_size {
    window
      .set_size(tauri::Size::Logical(tauri::LogicalSize::new(width, height)))
      .map_err(|error| error.to_string())?;
  }
  window.center().map_err(|error| error.to_string())
}

/// 创建或复用指定 label 的窗口，并默认跟随调用方或主窗口所在显示器居中。
///
/// @since Beta v0.14.4
///
/// # 参数
/// - `caller`: 发起调用的窗口。
/// - `app_handle`: 应用句柄。
/// - `label`: 窗口 label。
/// - `url`: 窗口 URL。
/// - `option`: 窗口配置。
///
/// # 返回
/// - `Ok(())`: 窗口已创建或复用。
/// - `Err(String)`: 窗口操作失败的错误描述。
#[tauri::command]
pub async fn create_window(
  caller: WebviewWindow,
  app_handle: AppHandle,
  label: String,
  url: String,
  option: WindowConfig,
) -> Result<(), String> {
  with_window_label_lock(&label, || {
    let target_monitor = resolve_anchor_monitor(&app_handle, Some(&caller));
    if let Some(window) = app_handle.get_webview_window(&label) {
      if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
      }
      let current_url = window.url().map_err(|error| error.to_string())?;
      let target_url = current_url.join(&url).map_err(|error| format!("窗口链接无效：{error}"))?;
      if !option.visible {
        window.hide().map_err(|error| error.to_string())?;
      }
      center_window_on_monitor(
        &window,
        target_monitor.as_ref(),
        Some((option.width, option.height)),
      )?;
      window.set_resizable(option.resizable).map_err(|error| error.to_string())?;
      window.set_title(&option.title).map_err(|error| error.to_string())?;
      window.navigate(target_url).map_err(|error| error.to_string())?;
      if option.visible {
        window.show().map_err(|error| error.to_string())?;
        window.set_focus().map_err(|error| error.to_string())?;
      }
      return Ok(());
    }

    let window = WebviewWindowBuilder::new(&app_handle, &label, WebviewUrl::App(url.into()))
      .inner_size(option.width, option.height)
      .resizable(option.resizable)
      .visible(false)
      .title(option.title)
      .additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required")
      .build()
      .map_err(|error| error.to_string())?;
    center_window_on_monitor(
      &window,
      target_monitor.as_ref(),
      Some((option.width, option.height)),
    )?;
    if option.visible {
      window.show().map_err(|error| error.to_string())?;
      window.set_focus().map_err(|error| error.to_string())?;
    }
    Ok(())
  })
  .await
}

/// 销毁指定 label 的窗口。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `label`: 窗口 label。
///
/// # 返回
/// - `Ok(())`: 窗口已销毁。
/// - `Err(String)`: 销毁失败的错误描述。
#[tauri::command]
pub async fn destroy_window(app_handle: AppHandle, label: String) -> Result<(), String> {
  destroy_window_by_label(&app_handle, &label).await
}

/// 在指定窗口中执行 JavaScript。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `label`: 窗口 label。
/// - `js`: 要执行的脚本。
///
/// # 返回
/// - `Ok(())`: 执行成功。
/// - `Err(String)`: 未找到窗口或执行失败的错误描述。
#[tauri::command]
pub async fn execute_js(app_handle: AppHandle, label: String, js: String) -> Result<(), String> {
  with_window_label_lock(&label, || {
    let window =
      app_handle.get_webview_window(&label).ok_or_else(|| format!("未找到窗口：{label}"))?;
    window.eval(js).map_err(|error| error.to_string())
  })
  .await
}

/// 计算目录中所有文件的总字节数。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `path`: 目录路径。
/// - `ignore_missing`: 是否忽略扫描期间已消失的目录项和文件；缺省为 `false`。
///
/// # 返回
/// - `Ok(u64)`: 目录大小。
/// - `Err(String)`: 读取失败或大小溢出的错误描述。
#[tauri::command]
pub async fn get_dir_size(path: String, ignore_missing: Option<bool>) -> Result<u64, String> {
  let ignore_missing = ignore_missing.unwrap_or(false);
  tauri::async_runtime::spawn_blocking(move || {
    let mut size = 0_u64;
    for entry in walkdir::WalkDir::new(path) {
      let entry = match entry {
        Ok(entry) => entry,
        Err(error)
          if ignore_missing
            && error
              .io_error()
              .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
        {
          continue;
        }
        Err(error) => return Err(format!("读取目录内容失败：{error}")),
      };
      if entry.file_type().is_file() {
        let metadata = match entry.metadata() {
          Ok(metadata) => metadata,
          Err(error)
            if ignore_missing
              && error
                .io_error()
                .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
          {
            continue;
          }
          Err(error) => return Err(format!("读取文件大小失败：{error}")),
        };
        size = size.checked_add(metadata.len()).ok_or_else(|| "目录大小溢出".to_string())?;
      }
    }
    Ok(size)
  })
  .await
  .map_err(|error| format!("目录大小统计任务异常退出：{error}"))?
}

/// 清除应用内嵌 WebView 的磁盘缓存。
///
/// @since Beta v0.14.2
#[tauri::command]
pub async fn clear_app_cache(app_handle: AppHandle) -> Result<(), String> {
  #[cfg(target_os = "windows")]
  {
    return clear_windows_cache(app_handle, true).await;
  }

  #[cfg(not(target_os = "windows"))]
  {
    clear_platform_cache(app_handle)
  }
}

/// 判断网页资源与脚本缓存是否达到清理阈值，缺失目录视为零。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `profile_dir`: WebView2 默认 Profile 目录。
/// - `limit`: 触发清理的字节数。
#[cfg(target_os = "windows")]
fn app_cache_exceeds_limit(profile_dir: &std::path::Path, limit: u64) -> Result<bool, String> {
  let mut size = 0_u64;
  for name in ["Cache", "Code Cache"] {
    for entry in walkdir::WalkDir::new(profile_dir.join(name)) {
      let entry = match entry {
        Ok(entry) => entry,
        Err(error)
          if error.io_error().is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
        {
          continue;
        }
        Err(error) => return Err(format!("读取缓存目录失败：{error}")),
      };
      if !entry.file_type().is_file() {
        continue;
      }
      let metadata = match entry.metadata() {
        Ok(metadata) => metadata,
        Err(error)
          if error.io_error().is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
        {
          continue;
        }
        Err(error) => return Err(format!("读取缓存大小失败：{error}")),
      };
      size = size.saturating_add(metadata.len());
      if size > limit {
        return Ok(true);
      }
    }
  }
  Ok(false)
}

/// 按阈值检查缓存，超过指定阈值后只清理可重新下载的磁盘资源。
///
/// 启动时和设置保存后都可调用；保留 Cookie、DOM 存储和网站离线 CacheStorage。
/// 阈值为 `0` 时跳过扫描与清理。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `threshold_mib`: 触发清理的 MiB 阈值。
///
/// # 返回
/// - `Ok(())`: 检查完成。
/// - `Err(String)`: 当前平台不支持、扫描失败或清理失败。
#[tauri::command]
pub async fn trim_app_cache(app_handle: AppHandle, threshold_mib: u32) -> Result<(), String> {
  #[cfg(not(target_os = "windows"))]
  {
    let _ = (app_handle, threshold_mib);
    return Err("当前平台不支持按阈值清理 WebView 缓存".to_string());
  }

  #[cfg(target_os = "windows")]
  {
    if threshold_mib == 0 {
      return Ok(());
    }
    let threshold_bytes = u64::from(threshold_mib) * 1024 * 1024;
    let profile_dir = app_handle
      .path()
      .app_cache_dir()
      .map_err(|error| error.to_string())?
      .join("EBWebView/Default");
    let exceeds_limit = tauri::async_runtime::spawn_blocking(move || {
      app_cache_exceeds_limit(&profile_dir, threshold_bytes)
    })
    .await
    .map_err(|error| error.to_string())??;
    if exceeds_limit {
      clear_windows_cache(app_handle, false).await?;
      log::info!("[app-cache] 已清理超过 {threshold_mib} MiB 的网页磁盘缓存");
    }
    Ok(())
  }
}

/// Windows：通过 WebView2 官方接口清除磁盘缓存。
/// 运行中的 WebView 进程会占用缓存文件，直接删除目录会报“文件占用”，故改用 ClearBrowsingData。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `app_handle`: 应用句柄。
/// - `include_cache_storage`: 手动清理时同时清除网站的 CacheStorage。
#[cfg(target_os = "windows")]
async fn clear_windows_cache(
  app_handle: AppHandle,
  include_cache_storage: bool,
) -> Result<(), String> {
  use std::time::Duration;
  use webview2_com::ClearBrowsingDataCompletedHandler;
  use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE, COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
    ICoreWebView2_13, ICoreWebView2Profile2,
  };
  use windows_core::Interface;

  // 主窗口与子窗口共享同一 WebView2 用户数据目录，清除任一窗口的 Profile 即可。
  let window = app_handle
    .get_webview_window("TeyvatGuide")
    .or_else(|| app_handle.get_webview_window("mhy_client"))
    .ok_or_else(|| "未找到可用的 WebView 窗口，无法清除缓存".to_string())?;

  let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
  let tx_handler = tx.clone();

  window
    .with_webview(move |webview| {
      let initiated: Result<(), String> = (|| -> webview2_com::Result<()> {
        unsafe {
          let controller = webview.controller();
          let core_webview = controller.CoreWebView2()?;
          let profile = core_webview.cast::<ICoreWebView2_13>()?.Profile()?;
          let profile2 = profile.cast::<ICoreWebView2Profile2>()?;
          let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
            let _ = tx_handler.send(result.map_err(|error| error.to_string()));
            Ok(())
          }));
          let mut kinds = COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE;
          if include_cache_storage {
            kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE;
          }
          profile2.ClearBrowsingData(kinds, &handler)?;
          Ok(())
        }
      })()
      .map_err(|error: webview2_com::Error| error.to_string());

      if let Err(error) = initiated {
        let _ = tx.send(Err(error));
      }
    })
    .map_err(|error| error.to_string())?;

  tauri::async_runtime::spawn_blocking(move || {
    rx.recv_timeout(Duration::from_secs(15))
      .map_err(|error| format!("等待 WebView2 清除缓存完成失败：{error}"))?
  })
  .await
  .map_err(|error| error.to_string())?
}

/// macOS：直接删除 WebKit 缓存目录。
#[cfg(target_os = "macos")]
fn clear_platform_cache(app_handle: AppHandle) -> Result<(), String> {
  let app_cache_dir = app_handle.path().app_cache_dir().map_err(|error| error.to_string())?;
  let cache_dir = app_cache_dir.join("WebKit");
  if cache_dir.exists() {
    std::fs::remove_dir_all(&cache_dir)
      .map_err(|error| format!("清除缓存目录 {} 失败：{error}", cache_dir.display()))?;
  }
  Ok(())
}

/// 清理超过一周的按日切割日志；当前正在写入的文件不会被选中。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearAppLogsResult {
  pub removed: u32,
  pub failed: u32,
}

/// 返回系统文件管理器可直接访问的路径。
///
/// @since Beta v0.14.2
#[tauri::command]
pub fn resolve_external_path(app_handle: AppHandle, path: String) -> Result<String, String> {
  let path = path.trim();
  if path.is_empty() {
    return Err("路径不能为空".to_string());
  }
  let source = std::path::PathBuf::from(path);
  if !source.is_absolute() {
    return Err("路径必须是绝对路径".to_string());
  }

  #[cfg(not(target_os = "windows"))]
  let _ = &app_handle;

  #[cfg(target_os = "windows")]
  if let Ok(package_family_name) = crate::loopback::get_package_family_name() {
    let local_data_dir = app_handle
      .path()
      .local_data_dir()
      .map_err(|error| format!("读取本地数据目录失败：{error}"))?;
    let roaming_data_dir =
      app_handle.path().data_dir().map_err(|error| format!("读取漫游数据目录失败：{error}"))?;
    if let Some(redirected) =
      msix_redirected_path(&source, &local_data_dir, &roaming_data_dir, &package_family_name)
    {
      if redirected.exists() {
        return Ok(redirected.to_string_lossy().into_owned());
      }
    }
  }

  Ok(source.to_string_lossy().into_owned())
}

/// 将 MSIX 重定向路径映射到本地缓存目录。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `source`: 源路径。
/// - `local_data_dir`: 本地数据目录。
/// - `roaming_data_dir`: 漫游数据目录。
/// - `package_family_name`: 包族名。
///
/// # 返回
/// 映射后的路径，无法映射时返回 `None`。
#[cfg(target_os = "windows")]
fn msix_redirected_path(
  source: &std::path::Path,
  local_data_dir: &std::path::Path,
  roaming_data_dir: &std::path::Path,
  package_family_name: &str,
) -> Option<std::path::PathBuf> {
  if source.components().any(|component| component == std::path::Component::ParentDir) {
    return None;
  }
  let package_cache_dir =
    local_data_dir.join("Packages").join(package_family_name).join("LocalCache");
  if let Ok(relative) = source.strip_prefix(local_data_dir) {
    return Some(package_cache_dir.join("Local").join(relative));
  }
  if let Ok(relative) = source.strip_prefix(roaming_data_dir) {
    return Some(package_cache_dir.join("Roaming").join(relative));
  }
  None
}

/// 清理超过一周的按日切割日志。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
///
/// # 返回
/// - `Ok(ClearAppLogsResult)`: 已删除与删除失败的数量。
/// - `Err(String)`: 读取日志目录失败的错误描述。
#[tauri::command]
pub fn clear_app_logs(app_handle: AppHandle) -> Result<ClearAppLogsResult, String> {
  let log_dir =
    app_handle.path().app_log_dir().map_err(|error| format!("读取日志目录失败：{error}"))?;
  if !log_dir.exists() {
    return Ok(ClearAppLogsResult { removed: 0, failed: 0 });
  }
  let today = chrono::Local::now().date_naive();
  let entries =
    std::fs::read_dir(&log_dir).map_err(|error| format!("读取日志目录失败：{error}"))?;
  let mut removed = 0_u32;
  let mut failed = 0_u32;
  for entry in entries {
    let entry = entry.map_err(|error| format!("读取日志项失败：{error}"))?;
    let path = entry.path();
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
      continue;
    };
    if !is_expired_daily_log(name, today) {
      continue;
    }
    match std::fs::remove_file(&path) {
      Ok(()) => removed += 1,
      Err(error) => {
        log::warn!("[clear_app_logs] 删除 {name} 失败：{error}");
        failed += 1;
      }
    }
  }
  Ok(ClearAppLogsResult { removed, failed })
}

/// 确保用户数据目录存在；不走前端 fs 插件作用域。
#[tauri::command]
pub fn ensure_user_data_dir(path: String) -> Result<(), String> {
  let path = path.trim();
  if path.is_empty() {
    return Err("用户数据目录不能为空".to_string());
  }
  std::fs::create_dir_all(path).map_err(|error| format!("创建用户数据目录失败：{error}"))
}

/// 备份/恢复使用的目录项，字段名对齐 `@tauri-apps/plugin-fs` 的 `DirEntry`。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFsDirEntry {
  pub name: String,
  pub is_directory: bool,
  pub is_file: bool,
  pub is_symlink: bool,
}

/// 校验并解析应用文件系统路径，禁止访问 WebView 数据目录。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `path`: 待解析的路径。
///
/// # 返回
/// - `Ok(PathBuf)`: 解析后的路径。
/// - `Err(String)`: 路径为空或访问受限的错误描述。
fn prepare_app_fs_path(path: &str) -> Result<std::path::PathBuf, String> {
  let trimmed = path.trim();
  if trimmed.is_empty() {
    return Err("路径不能为空".to_string());
  }
  let resolved = std::path::PathBuf::from(trimmed);
  if resolved.components().any(|component| component.as_os_str().eq_ignore_ascii_case("EBWebView"))
  {
    return Err("禁止访问 WebView 数据目录".to_string());
  }
  Ok(resolved)
}

/// 判断路径是否存在；不走前端 fs 插件作用域。
#[tauri::command]
pub fn app_fs_exists(path: String) -> Result<bool, String> {
  let path = prepare_app_fs_path(&path)?;
  Ok(path.exists())
}

/// 创建目录；不走前端 fs 插件作用域。
#[tauri::command]
pub fn app_fs_mkdir(path: String, recursive: Option<bool>) -> Result<(), String> {
  let path = prepare_app_fs_path(&path)?;
  if recursive.unwrap_or(false) {
    std::fs::create_dir_all(&path).map_err(|error| format!("创建目录失败：{error}"))
  } else {
    std::fs::create_dir(&path).map_err(|error| format!("创建目录失败：{error}"))
  }
}

/// 写入文本文件；不走前端 fs 插件作用域。
#[tauri::command]
pub fn app_fs_write_text_file(path: String, contents: String) -> Result<(), String> {
  let path = prepare_app_fs_path(&path)?;
  if let Some(parent) = path.parent() {
    if !parent.as_os_str().is_empty() {
      std::fs::create_dir_all(parent).map_err(|error| format!("创建文件目录失败：{error}"))?;
    }
  }
  std::fs::write(&path, contents).map_err(|error| format!("写入文件失败：{error}"))
}

/// 读取文本文件；不走前端 fs 插件作用域。
#[tauri::command]
pub fn app_fs_read_text_file(path: String) -> Result<String, String> {
  let path = prepare_app_fs_path(&path)?;
  std::fs::read_to_string(&path).map_err(|error| format!("读取文件失败：{error}"))
}

/// 读取目录项；不走前端 fs 插件作用域。
#[tauri::command]
pub fn app_fs_read_dir(path: String) -> Result<Vec<AppFsDirEntry>, String> {
  let path = prepare_app_fs_path(&path)?;
  let entries = std::fs::read_dir(&path).map_err(|error| format!("读取目录失败：{error}"))?;
  let mut result = Vec::new();
  for entry in entries {
    let entry = entry.map_err(|error| format!("读取目录项失败：{error}"))?;
    let file_type = entry.file_type().map_err(|error| format!("读取目录项类型失败：{error}"))?;
    result.push(AppFsDirEntry {
      name: entry.file_name().to_string_lossy().into_owned(),
      is_directory: file_type.is_dir(),
      is_file: file_type.is_file(),
      is_symlink: file_type.is_symlink(),
    });
  }
  Ok(result)
}

/// 判断按日切割日志是否已超过 7 天。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `name`: 日志文件名。
/// - `today`: 当前日期。
///
/// # 返回
/// 是否过期。
fn is_expired_daily_log(name: &str, today: chrono::NaiveDate) -> bool {
  let Some(stem) = name.strip_suffix(".log") else {
    return false;
  };
  let Ok(date) = chrono::NaiveDate::parse_from_str(stem, "%Y-%m-%d") else {
    return false;
  };
  today.signed_duration_since(date) >= chrono::TimeDelta::days(7)
}

/// 其它平台暂不支持清除 WebView 缓存。
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn clear_platform_cache(_app_handle: AppHandle) -> Result<(), String> {
  Err("当前平台不支持清除 WebView 缓存".to_string())
}

/// 判断当前进程是否以管理员权限运行。
///
/// @since Beta v0.12.0
///
/// # 返回
/// 是否已提权；非 Windows 平台返回 `false`。
#[tauri::command]
pub fn is_in_admin() -> bool {
  #[cfg(not(target_os = "windows"))]
  {
    return false;
  }
  #[cfg(target_os = "windows")]
  {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
      GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
      let mut token_handle: HANDLE = std::ptr::null_mut();
      if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token_handle) == 0 {
        return false;
      }

      let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
      let mut return_length = 0;

      let result = GetTokenInformation(
        token_handle,
        TokenElevation,
        &mut elevation as *mut _ as *mut _,
        std::mem::size_of::<TOKEN_ELEVATION>() as u32,
        &mut return_length,
      );

      CloseHandle(token_handle);

      result != 0 && elevation.TokenIsElevated != 0
    }
  }
}

/// 关闭所有子窗口并隐藏主窗口到托盘。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
///
/// # 返回
/// - `Ok(())`: 已隐藏。
/// - `Err(String)`: 隐藏失败的错误描述。
#[tauri::command]
pub async fn hide_main_window(app_handle: AppHandle) -> Result<(), String> {
  // 关闭所有子窗口
  destroy_sub_windows(app_handle.clone()).await?;
  // 隐藏主窗口
  if let Some(window) = app_handle.get_webview_window("TeyvatGuide") {
    window.hide().map_err(|error| error.to_string())?;
  }
  Ok(())
}

/// 关闭所有子窗口并退出应用。
///
/// @since Beta v0.12.0
///
/// # 参数
/// - `app_handle`: 应用句柄。
///
/// # 返回
/// - `Ok(())`: 已触发退出。
/// - `Err(String)`: 关闭子窗口失败的错误描述。
#[tauri::command]
pub async fn quit_app(app_handle: AppHandle) -> Result<(), String> {
  // 关闭所有子窗口
  destroy_sub_windows(app_handle.clone()).await?;
  // 退出应用
  app_handle.exit(0);
  Ok(())
}

/// 获取当前系统的文本缩放比例（TextScaleFactor）
/// 返回值示例：1.0 表示 100%，1.25 表示 125%
#[tauri::command]
pub fn read_text_scale() -> Result<f64, String> {
  utils::read_text_scale_factor()
}

/// 判断当前应用是否以 MSIX 包形式运行。
///
/// @since Beta v0.12.0
///
/// # 返回
/// 是否为 MSIX 包；非 Windows 返回 `false`。
#[tauri::command]
pub fn is_msix() -> bool {
  #[cfg(not(windows))]
  {
    false
  }
  #[cfg(windows)]
  {
    use std::ptr;
    use widestring::U16CStr;
    use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    unsafe {
      let mut length: u32 = 0;
      let result = GetCurrentPackageFullName(&mut length, ptr::null_mut());
      if result != ERROR_INSUFFICIENT_BUFFER {
        println!("Not running in MSIX package. Error code: {}", result);
        return false;
      }
      let mut buffer = vec![0u16; length as usize];
      let result = GetCurrentPackageFullName(&mut length, buffer.as_mut_ptr());
      if result != 0 {
        println!("Failed to retrieve package full name. Error code: {}", result);
        return false;
      }
      let pkg_name = U16CStr::from_ptr_str(buffer.as_ptr());
      println!("MSIX Package Full Name: {}", pkg_name.to_string_lossy());
      true
    }
  }
}

/// 判断指定名称的进程是否正在运行。
///
/// @since Beta v0.14.2
///
/// # 参数
/// - `process_name`: 进程名。
///
/// # 返回
/// 是否存在匹配进程；非 Windows 返回 `false`。
#[tauri::command]
pub fn is_process_running(process_name: String) -> bool {
  #[cfg(not(target_os = "windows"))]
  {
    let _ = &process_name;
    false
  }
  #[cfg(target_os = "windows")]
  {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
      CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
      TH32CS_SNAPPROCESS,
    };
    unsafe {
      // 创建进程快照
      let snapshot: HANDLE = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
      if snapshot == INVALID_HANDLE_VALUE {
        return false;
      }

      let mut entry: PROCESSENTRY32W = std::mem::zeroed();
      entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

      // 遍历进程列表
      if Process32FirstW(snapshot, &mut entry) != 0 {
        loop {
          // 将 exe 文件名转为 Rust String
          let exe_name = {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            String::from_utf16_lossy(&entry.szExeFile[..len])
          };

          if exe_name.eq_ignore_ascii_case(&process_name) {
            CloseHandle(snapshot);
            return true;
          }

          if Process32NextW(snapshot, &mut entry) == 0 {
            break;
          }
        }
      }

      CloseHandle(snapshot);
      false
    }
  }
}

#[cfg(test)]
mod tests {
  use super::{
    calculate_centered_logical_position, calculate_centered_position,
    calculate_transfer_probe_logical_size, calculate_transfer_probe_size,
    calculate_unclamped_centered_logical_position, calculate_unclamped_centered_position,
    normalize_scale_factor,
  };
  use tauri::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};

  /// 验证主屏、正偏移副屏、负坐标副屏与超大窗口下的工作区居中坐标计算。
  /// @since Beta v0.14.4
  #[test]
  fn calculates_centered_position_across_monitors() {
    // 主屏 1920x1040 工作区
    assert_eq!(
      calculate_centered_position(
        PhysicalPosition::new(0, 0),
        PhysicalSize::new(1920, 1040),
        PhysicalSize::new(960, 720),
      ),
      PhysicalPosition::new(480, 160),
    );
    // 右侧副屏 (x = 2560, y = 120)
    assert_eq!(
      calculate_centered_position(
        PhysicalPosition::new(2560, 120),
        PhysicalSize::new(1920, 1040),
        PhysicalSize::new(960, 720),
      ),
      PhysicalPosition::new(3040, 280),
    );
    // 左侧/上方负坐标副屏 (x = -1920, y = -1080)
    assert_eq!(
      calculate_centered_position(
        PhysicalPosition::new(-1920, -1080),
        PhysicalSize::new(1920, 1040),
        PhysicalSize::new(960, 720),
      ),
      PhysicalPosition::new(-1440, -920),
    );
    // 窗口大于工作区时贴齐目标工作区左上角，防止标题栏越界丢失
    assert_eq!(
      calculate_centered_position(
        PhysicalPosition::new(-1920, 0),
        PhysicalSize::new(800, 600),
        PhysicalSize::new(960, 720),
      ),
      PhysicalPosition::new(-1920, 0),
    );
  }

  /// 验证 macOS 2x -> 1x 外接屏逻辑坐标居中与探测尺寸计算。
  /// @since Beta v0.14.4
  #[test]
  fn calculates_logical_transfer_and_center_for_macos() {
    assert_eq!(normalize_scale_factor(0.0), 1.0);
    assert_eq!(normalize_scale_factor(f64::NAN), 1.0);
    assert_eq!(normalize_scale_factor(2.0), 2.0);
    // 右侧 1x 外接屏：逻辑工作区 (1920, 25), 1920x1055
    let work_pos = LogicalPosition::new(1920.0, 25.0);
    let work_size = LogicalSize::new(1920.0, 1055.0);
    assert_eq!(
      calculate_transfer_probe_logical_size(work_size, Some((960.0, 720.0))),
      LogicalSize::new(960.0, 527.5),
    );
    assert_eq!(
      calculate_centered_logical_position(work_pos, work_size, LogicalSize::new(960.0, 748.0)),
      LogicalPosition::new(2400.0, 179.0),
    );
    // 窗口大于目标工作区时居中探测坐标保留负偏移以最大化目标屏重叠面积
    assert_eq!(
      calculate_unclamped_centered_logical_position(
        LogicalPosition::new(-800.0, 0.0),
        LogicalSize::new(800.0, 1280.0),
        LogicalSize::new(1280.0, 800.0),
      ),
      LogicalPosition::new(-1040.0, 240.0),
    );
  }

  /// 验证 Windows 高缩放主屏切往左侧低缩放竖屏时的探测尺寸与回退居中坐标。
  /// @since Beta v0.14.4
  #[test]
  fn calculates_physical_transfer_probe_for_mixed_dpi_windows() {
    // 左侧 1080x1920 @ 100% 竖屏工作区，目标窗口 960x720 逻辑尺寸
    let probe =
      calculate_transfer_probe_size(PhysicalSize::new(1080, 1920), 1.0, Some((960.0, 720.0)));
    assert_eq!(probe, PhysicalSize::new(540, 720));
    assert_eq!(
      calculate_transfer_probe_size(PhysicalSize::new(1080, 1920), 1.0, None),
      PhysicalSize::new(540, 960),
    );
    // 最小尺寸受限仍超过左侧竖屏宽度时，回退坐标使窗口中心对齐左侧竖屏中心以最大化重叠面积
    assert_eq!(
      calculate_unclamped_centered_position(
        PhysicalPosition::new(-1080, 0),
        PhysicalSize::new(1080, 1920),
        PhysicalSize::new(2000, 1500),
      ),
      PhysicalPosition::new(-1540, 210),
    );
  }
}
