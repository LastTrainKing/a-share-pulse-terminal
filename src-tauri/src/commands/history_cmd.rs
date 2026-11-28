//! 历史回放命令。

use std::sync::Arc;

use tauri::State;

use crate::domain::views::{HistoryDayDto, HistoryDayInfo, MarketMinute, SectorView, StockRow};
use crate::error::AppResult;
use crate::infra::now_ms;
use crate::state::AppState;
use crate::storage::dao;

#[tauri::command]
pub fn history_days(state: State<'_, Arc<AppState>>) -> AppResult<Vec<HistoryDayInfo>> {
    let conn = state.db.reader()?;
    dao::list_days(&conn)
}

#[tauri::command]
pub fn history_day(state: State<'_, Arc<AppState>>, day: String) -> AppResult<HistoryDayDto> {
    let conn = state.db.reader()?;
    let market_series = dao::market_series(&conn, &day)?;
    let events = dao::events_of_day(&conn, &day, 120)?;
    let latest = dao::latest_minute(&conn, &day)?;
    let top_sectors = match latest.clone() {
        Some(minute) => {
            let mut rows = dao::sectors_at(&conn, &day, &minute)?;
            rows.sort_by(|a, b| b.heat.partial_cmp(&a.heat).unwrap_or(std::cmp::Ordering::Equal));
            rows.truncate(20);
            rows
        }
        None => Vec::new(),
    };
    let limit_up_count = market_series.iter().map(|m| m.limit_up).max().unwrap_or(0);
    Ok(HistoryDayDto {
        day,
        market_series,
        events,
        top_sectors,
        limit_up_count,
    })
}

#[tauri::command]
pub fn history_sectors(
    state: State<'_, Arc<AppState>>,
    day: String,
    minute: String,
) -> AppResult<Vec<SectorView>> {
    let conn = state.db.reader()?;
    dao::sectors_at(&conn, &day, &minute)
}

#[tauri::command]
pub fn history_pool(
    state: State<'_, Arc<AppState>>,
    day: String,
    minute: String,
    pool: String,
) -> AppResult<Vec<StockRow>> {
    let conn = state.db.reader()?;
    let pool = if pool == "broken" { "broken" } else { "sealed" };
    dao::pool_members_at(&conn, &day, &minute, pool)
}

#[tauri::command]
pub fn history_minutes(state: State<'_, Arc<AppState>>, day: String) -> AppResult<Vec<MarketMinute>> {
    let conn = state.db.reader()?;
    dao::market_series(&conn, &day)
}

#[tauri::command]
pub fn history_sector_series(
    state: State<'_, Arc<AppState>>,
    day: String,
    code: String,
) -> AppResult<Vec<crate::domain::MinutePoint>> {
    let conn = state.db.reader()?;
    dao::sector_series(&conn, &day, &code)
}

#[tauri::command]
pub fn server_time() -> i64 {
    now_ms()
}
