//! 行情相关 Tauri 命令。

use std::sync::Arc;

use tauri::State;

use crate::domain::views::{BootstrapDto, CockpitDto, SectorDetailDto, SectorView};
use crate::domain::SectorKind;
use crate::error::{AppError, AppResult};
use crate::state::{session_of, snapshot, AppState};
use crate::storage::dao;

#[tauri::command]
pub fn get_bootstrap(state: State<'_, Arc<AppState>>) -> AppResult<BootstrapDto> {
    let cache = state.cache.read();
    let session = session_of(&cache);
    let watchlist = {
        let conn = state.db.reader()?;
        dao::list_watchlist(&conn).unwrap_or_default()
    };
    let layout = {
        let conn = state.db.reader()?;
        dao::load_layout(&conn).ok().flatten()
    };
    let settings = state.cfg.read().clone();
    Ok(BootstrapDto {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        naming: settings.naming.clone(),
        session,
        health: state.health.view().iter().map(|h| crate::domain::HealthDto {
            class: h.class.clone(),
            label: h.label.clone(),
            ok: h.ok,
            consecutive_failures: h.consecutive_failures,
            circuit_open: h.circuit_open,
            last_latency_ms: h.last_latency_ms,
            last_error: h.last_error.clone(),
            last_ok_at: h.last_ok_at,
            requests: h.requests,
            failures: h.failures,
        }).collect(),
        watchlist,
        layout,
        data_dir: state.dir.to_string_lossy().to_string(),
        calendar: cache.calendar.clone(),
        calendar_verified: cache.calendar_verified,
        started_at: state.started_at,
        degraded: cache.degraded,
        settings,
    })
}

#[tauri::command]
pub fn get_cockpit(state: State<'_, Arc<AppState>>) -> AppResult<CockpitDto> {
    Ok(snapshot::cockpit(&state))
}

#[tauri::command]
pub fn get_sectors(state: State<'_, Arc<AppState>>, kind: String) -> AppResult<Vec<SectorView>> {
    let kind = SectorKind::parse(&kind).ok_or_else(|| AppError::other("板块类型无效"))?;
    Ok(snapshot::sectors(&state, kind))
}

#[tauri::command]
pub fn get_sector_detail(state: State<'_, Arc<AppState>>, code: String) -> AppResult<SectorDetailDto> {
    Ok(snapshot::sector_detail(&state, &code))
}

#[tauri::command]
pub fn manual_refresh(state: State<'_, Arc<AppState>>) -> AppResult<()> {
    state.request_refresh();
    Ok(())
}

#[tauri::command]
pub fn get_health(state: State<'_, Arc<AppState>>) -> AppResult<Vec<crate::domain::HealthDto>> {
    Ok(state.health.view().iter().map(|h| crate::domain::HealthDto {
        class: h.class.clone(),
        label: h.label.clone(),
        ok: h.ok,
        consecutive_failures: h.consecutive_failures,
        circuit_open: h.circuit_open,
        last_latency_ms: h.last_latency_ms,
        last_error: h.last_error.clone(),
        last_ok_at: h.last_ok_at,
        requests: h.requests,
        failures: h.failures,
    }).collect())
}
