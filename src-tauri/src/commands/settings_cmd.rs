//! 设置中心命令：读取、校验保存、重置、开机自启。

use std::sync::Arc;

use tauri::State;

use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> AppResult<AppConfig> {
    Ok(state.cfg.read().clone())
}

#[tauri::command]
pub fn save_settings(state: State<'_, Arc<AppState>>, settings: AppConfig) -> AppResult<AppConfig> {
    let mut settings = settings;
    settings.normalize();
    settings.validate()?;
    settings.save(&state.dir)?;
    *state.cfg.write() = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn reset_settings(state: State<'_, Arc<AppState>>) -> AppResult<AppConfig> {
    let settings = AppConfig::default();
    settings.save(&state.dir)?;
    *state.cfg.write() = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn set_autostart(state: State<'_, Arc<AppState>>, enabled: bool) -> AppResult<String> {
    let exe = std::env::current_exe().map_err(|e| AppError::other(format!("获取程序路径失败: {e}")))?;
    #[cfg(windows)]
    {
        let status = if enabled {
            std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "ASharePulseTerminal",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &format!("\"{}\"", exe.display()),
                    "/f",
                ])
                .status()
        } else {
            std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "ASharePulseTerminal",
                    "/f",
                ])
                .status()
        };
        match status {
            Ok(s) if s.success() => {}
            _ => return Err(AppError::other("写入开机自启注册表失败")),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (enabled, exe);
    }
    {
        let mut cfg = state.cfg.write();
        cfg.automation.autostart = enabled;
        cfg.save(&state.dir)?;
    }
    Ok(if enabled {
        "已开启开机自启".into()
    } else {
        "已关闭开机自启".into()
    })
}

#[tauri::command]
pub fn get_data_dir(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    Ok(state.dir.to_string_lossy().to_string())
}
