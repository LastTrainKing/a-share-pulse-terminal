//! 专题、自选、布局、导出与运维命令。

use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;

use crate::domain::views::{BigGainDto, SurgeDto, TopicsDto};
use crate::error::{AppError, AppResult};
use crate::state::{snapshot, AppState};
use crate::storage::{dao, export_dir};

#[tauri::command]
pub fn get_topics(state: State<'_, Arc<AppState>>) -> AppResult<TopicsDto> {
    Ok(snapshot::topics(&state))
}

#[tauri::command]
pub fn get_big_gain(state: State<'_, Arc<AppState>>) -> AppResult<BigGainDto> {
    Ok(snapshot::big_gain(&state))
}

#[tauri::command]
pub fn get_surge(state: State<'_, Arc<AppState>>) -> AppResult<SurgeDto> {
    Ok(snapshot::surge(&state))
}

#[tauri::command]
pub fn list_watchlist(state: State<'_, Arc<AppState>>) -> AppResult<Vec<serde_json::Value>> {
    let conn = state.db.reader()?;
    dao::list_watchlist(&conn)
}

#[tauri::command]
pub fn add_watch(state: State<'_, Arc<AppState>>, code: String, name: String, kind: String) -> AppResult<()> {
    if code.trim().is_empty() {
        return Err(AppError::other("代码不能为空"));
    }
    let conn = state.db.writer()?;
    dao::add_watch(&conn, &code, &name, &kind, "默认分组")?;
    Ok(())
}

#[tauri::command]
pub fn remove_watch(state: State<'_, Arc<AppState>>, code: String) -> AppResult<()> {
    let conn = state.db.writer()?;
    dao::remove_watch(&conn, &code)?;
    Ok(())
}

#[tauri::command]
pub fn reorder_watch(state: State<'_, Arc<AppState>>, codes: Vec<String>) -> AppResult<()> {
    let conn = state.db.writer()?;
    dao::reorder_watch(&conn, &codes)?;
    Ok(())
}

#[tauri::command]
pub fn save_layout(state: State<'_, Arc<AppState>>, json: String) -> AppResult<()> {
    if json.len() > 200_000 {
        return Err(AppError::other("布局数据过大"));
    }
    let conn = state.db.writer()?;
    dao::save_layout(&conn, &json)?;
    Ok(())
}

#[tauri::command]
pub fn load_layout(state: State<'_, Arc<AppState>>) -> AppResult<Option<String>> {
    let conn = state.db.reader()?;
    dao::load_layout(&conn)
}

#[tauri::command]
pub fn export_csv(
    state: State<'_, Arc<AppState>>,
    filename: String,
    content: String,
) -> AppResult<String> {
    let dir = export_dir(&state.dir);
    std::fs::create_dir_all(&dir)?;
    let safe: String = filename
        .chars()
        .map(|c| if c.is_alphanumeric() || "-_.() （）".contains(c) { c } else { '_' })
        .collect();
    let path = dir.join(format!(
        "{}_{}",
        chrono::Local::now().format("%Y%m%d_%H%M%S"),
        safe
    ));
    std::fs::write(&path, content)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_data_dir(state: State<'_, Arc<AppState>>) -> AppResult<()> {
    open_path_internal(&state.dir.to_string_lossy())
}

#[tauri::command]
pub fn open_path(path: String) -> AppResult<()> {
    open_path_internal(&path)
}

fn open_path_internal(path: &str) -> AppResult<()> {
    let p = PathBuf::from(path);
    if !p.exists() {
        return Err(AppError::other("路径不存在"));
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| AppError::other(format!("打开目录失败: {e}")))?;
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| AppError::other(format!("打开目录失败: {e}")))?;
    }
    Ok(())
}

#[tauri::command]
pub fn backup_db(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    let path = crate::storage::backup_file(&state.db.path, &state.dir)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn restore_db(state: State<'_, Arc<AppState>>, path: String) -> AppResult<String> {
    crate::storage::restore_file(&state.db.path, &path)?;
    Ok("恢复完成，请重启应用以加载新数据库".into())
}

#[tauri::command]
pub fn read_logs(state: State<'_, Arc<AppState>>, limit: usize) -> AppResult<String> {
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(&state.log_dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "log").unwrap_or(false) {
                if let Ok(meta) = e.metadata() {
                    if let Ok(t) = meta.modified() {
                        if newest.as_ref().map(|(nt, _)| t > *nt).unwrap_or(true) {
                            newest = Some((t, p));
                        }
                    }
                }
            }
        }
    }
    let path = newest.map(|(_, p)| p).ok_or_else(|| AppError::other("暂无日志文件"))?;
    let text = std::fs::read_to_string(path)?;
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(limit.max(10));
    Ok(lines[start..].join("\n"))
}
