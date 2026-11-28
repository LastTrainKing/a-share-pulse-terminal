//! 数据访问对象：分钟采样写入、历史查询、自选股、布局、概念成分索引。

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};

use crate::domain::views::{HistoryDayInfo, MarketMinute, SectorView};
use crate::domain::{Event, MarketStats, Meta, MinutePoint, PoolStock, SectorKind, StockRow};
use crate::error::{AppError, AppResult};
use crate::metrics::{ranks_desc, SectorMetric};

/// 一分钟批量写入的参数。
pub struct MinuteBatch<'a> {
    pub day: &'a str,
    pub minute: &'a str,
    pub sectors: &'a [SectorView],
    pub market: &'a crate::domain::MarketStats,
    pub sealed: &'a [PoolStock],
    pub broken: &'a [PoolStock],
    pub big_rows: &'a [(String, String, f64, f64, String)],
    pub write_big: bool,
}

pub fn write_minute(conn: &mut Connection, batch: &MinuteBatch<'_>) -> AppResult<usize> {
    let tx = conn.transaction()?;
    let mut count = 0usize;
    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR REPLACE INTO sector(code, name, kind) VALUES(?1,?2,?3)",
        )?;
        for s in batch.sectors {
            stmt.execute(params![s.code, s.name, s.kind])?;
        }
    }
    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR REPLACE INTO sector_minute
             (day, minute, code, kind, pct, amount, up, down, limit_up, big_gain, heat, pct_score, score, surge, coverage)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        )?;
        for s in batch.sectors {
            stmt.execute(params![
                batch.day,
                batch.minute,
                s.code,
                s.kind,
                s.pct,
                s.amount,
                s.up,
                s.down,
                s.limit_up,
                s.big_gain,
                s.heat,
                s.pct_score,
                s.score,
                s.surge,
                s.coverage
            ])?;
            count += 1;
        }
    }
    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR REPLACE INTO market_minute
             (day, minute, up, down, flat, limit_up, limit_down, broken, touched, high5, high8, amount, coverage)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        )?;
        stmt.execute(params![
            batch.day,
            batch.minute,
            batch.market.up,
            batch.market.down,
            batch.market.flat,
            batch.market.limit_up,
            batch.market.limit_down,
            batch.market.broken,
            batch.market.touched,
            batch.market.high5,
            batch.market.high8,
            batch.market.amount,
            batch.market.coverage
        ])?;
    }
    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR REPLACE INTO pool_member
             (day, minute, pool, code, name, price, pct, first_time, last_time, open_count, seal_fund, industry, consecutive)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
        )?;
        for (pool, list) in [("sealed", batch.sealed), ("broken", batch.broken)] {
            for p in list {
                stmt.execute(params![
                    batch.day,
                    batch.minute,
                    pool,
                    p.code,
                    p.name,
                    p.price,
                    p.pct,
                    p.first_time,
                    p.last_time,
                    p.open_count,
                    p.seal_fund,
                    p.industry,
                    p.consecutive
                ])?;
            }
        }
    }
    if batch.write_big {
        let mut stmt = tx.prepare_cached(
            "INSERT OR REPLACE INTO big_member(day, minute, code, name, pct, amount, industry)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
        )?;
        for (code, name, pct, amount, industry) in batch.big_rows {
            stmt.execute(params![batch.day, batch.minute, code, name, pct, amount, industry])?;
        }
    }
    tx.commit()?;
    Ok(count)
}

pub fn insert_events(conn: &Connection, events: &[Event]) -> AppResult<()> {
    if events.is_empty() {
        return Ok(());
    }
    let mut stmt = conn.prepare_cached(
        "INSERT INTO event(day, ts, minute, kind, level, object_code, object_name, before, after, text, source)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
    )?;
    for e in events {
        stmt.execute(params![
            e.day, e.ts, e.minute, e.kind, e.level, e.object_code, e.object_name, e.before, e.after, e.text, e.source
        ])?;
    }
    Ok(())
}

pub fn upsert_day(conn: &Connection, day: &str, is_trading: bool, note: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO trading_day(day, is_trading, note, created_at) VALUES(?1,?2,?3,?4)
         ON CONFLICT(day) DO UPDATE SET is_trading=excluded.is_trading, note=excluded.note",
        params![day, if is_trading { 1 } else { 0 }, note, crate::infra::now_ms()],
    )?;
    Ok(())
}

pub fn upsert_sector(conn: &Connection, code: &str, name: &str, kind: SectorKind) -> AppResult<()> {
    conn.execute(
        "INSERT INTO sector(code, name, kind) VALUES(?1,?2,?3)
         ON CONFLICT(code) DO UPDATE SET name=excluded.name, kind=excluded.kind",
        params![code, name, kind.as_str()],
    )?;
    Ok(())
}

// ---------------- 历史查询 ----------------

fn meta_for(day: &str, minute: &str) -> Meta {
    let ts = chrono::NaiveDateTime::parse_from_str(&format!("{day} {minute}:00"), "%Y-%m-%d %H:%M:%S")
        .map(|d| d.and_local_timezone(chrono::Local).single().map(|x| x.timestamp_millis()).unwrap_or(0))
        .unwrap_or(0);
    let mut m = Meta::now("sqlite:history");
    m.fetch_time = ts;
    m.quote_time = Some(ts);
    m.is_closed_snapshot = true;
    m.status = "closed".into();
    m
}

pub fn list_days(conn: &Connection) -> AppResult<Vec<HistoryDayInfo>> {
    let mut stmt = conn.prepare(
        "SELECT trading_day.day, trading_day.note,
                (SELECT COUNT(*) FROM sector_minute sm WHERE sm.day = trading_day.day)
         FROM trading_day
         ORDER BY trading_day.day DESC
         LIMIT 200",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(HistoryDayInfo {
            day: r.get(0)?,
            note: r.get(1)?,
            rows: r.get(2)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn market_series(conn: &Connection, day: &str) -> AppResult<Vec<MarketMinute>> {
    let mut stmt = conn.prepare(
        "SELECT minute, up, down, flat, limit_up, limit_down, broken, high5, high8, amount
         FROM market_minute WHERE day=?1 ORDER BY minute ASC",
    )?;
    let rows = stmt.query_map([day], |r| {
        Ok(MarketMinute {
            minute: r.get(0)?,
            up: r.get(1)?,
            down: r.get(2)?,
            flat: r.get(3)?,
            limit_up: r.get(4)?,
            limit_down: r.get(5)?,
            broken: r.get(6)?,
            high5: r.get(7)?,
            high8: r.get(8)?,
            amount: r.get(9)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn events_of_day(conn: &Connection, day: &str, limit: usize) -> AppResult<Vec<Event>> {
    let mut stmt = conn.prepare(
        "SELECT id, ts, day, minute, kind, level, object_code, object_name, before, after, text, source
         FROM event WHERE day=?1 ORDER BY ts DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![day, limit as i64], |r| {
        Ok(Event {
            id: r.get(0)?,
            ts: r.get(1)?,
            day: r.get(2)?,
            minute: r.get(3)?,
            kind: r.get(4)?,
            level: r.get(5)?,
            object_code: r.get(6)?,
            object_name: r.get(7)?,
            before: r.get(8)?,
            after: r.get(9)?,
            text: r.get(10)?,
            source: r.get(11)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

fn view_from_row(day: &str, minute: &str, kind: &str, code: String, name: String, pct: f64, amount: f64, up: i64, down: i64, limit_up: i64, big_gain: i64, heat: f64, pct_score: f64, score: f64, surge: f64, coverage: String) -> SectorView {
    SectorView {
        code,
        name,
        kind: kind.to_string(),
        pct,
        price: 0.0,
        amount,
        up,
        down,
        flat: 0,
        up_ratio: if up + down > 0 { up as f64 / (up + down) as f64 } else { 0.5 },
        lead_name: String::new(),
        lead_code: String::new(),
        lead_pct: 0.0,
        main_inflow: None,
        limit_up,
        big_gain,
        coverage,
        amount_delta_5m: 0.0,
        amount_delta_ratio: 0.0,
        heat,
        heat_rank: 0,
        pct_score,
        pct_rank: 0,
        score,
        score_rank: 0,
        surge,
        surge_rank: 0,
        delta_5m: 0,
        persistence: 0.0,
        persistence_class: "观察型".into(),
        rank_slope: 0.0,
        meta: meta_for(day, minute),
    }
}

pub fn sectors_at(conn: &Connection, day: &str, minute: &str) -> AppResult<Vec<SectorView>> {
    let mut stmt = conn.prepare(
        "SELECT sm.code, s.name, sm.kind, sm.pct, sm.amount, sm.up, sm.down, sm.limit_up, sm.big_gain,
                sm.heat, sm.pct_score, sm.score, sm.surge, sm.coverage
         FROM sector_minute sm LEFT JOIN sector s ON s.code = sm.code
         WHERE sm.day=?1 AND sm.minute=?2 ORDER BY sm.heat DESC",
    )?;
    let rows = stmt.query_map(params![day, minute], |r| {
        let name: Option<String> = r.get(1)?;
        Ok(view_from_row(
            day,
            minute,
            &r.get::<_, String>(2)?,
            r.get(0)?,
            name.unwrap_or_default(),
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
            r.get(6)?,
            r.get(7)?,
            r.get(8)?,
            r.get(9)?,
            r.get(10)?,
            r.get(11)?,
            r.get(12)?,
            r.get(13)?,
        ))
    })?;
    let mut out: Vec<SectorView> = rows.filter_map(|r| r.ok()).collect();
    rank_views(&mut out);
    Ok(out)
}

pub fn latest_minute(conn: &Connection, day: &str) -> AppResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT MAX(minute) FROM market_minute WHERE day=?1")?;
    let v: Option<Option<String>> = stmt.query_row([day], |r| r.get(0)).optional()?;
    Ok(v.flatten())
}

/// 最近一次落盘的完整快照：用于启动时先渲染上一交易日，避免首屏长时间空白。
pub fn last_snapshot(conn: &Connection) -> AppResult<Option<(String, MarketStats, Vec<SectorView>)>> {
    let days = list_days(conn)?;
    let Some(day) = days.first().map(|d| d.day.clone()) else {
        return Ok(None);
    };
    let Some(minute) = latest_minute(conn, &day)? else {
        return Ok(None);
    };
    let sectors = sectors_at(conn, &day, &minute)?;
    let market = {
        let mut stmt = conn.prepare(
            "SELECT up, down, flat, limit_up, limit_down, broken, touched, high5, high8, amount, coverage
             FROM market_minute WHERE day=?1 AND minute=?2",
        )?;
        stmt.query_row(params![day, minute], |r| {
            Ok(MarketStats {
                up: r.get(0)?,
                down: r.get(1)?,
                flat: r.get(2)?,
                limit_up: r.get(3)?,
                limit_down: r.get(4)?,
                broken: r.get(5)?,
                touched: r.get(6)?,
                high5: r.get(7)?,
                high8: r.get(8)?,
                amount: r.get(9)?,
                scanned: 0,
                total: 0,
                coverage: r.get(10)?,
                scan_age_ms: 0,
            })
        })?
    };
    Ok(Some((day, market, sectors)))
}

pub fn sector_series(conn: &Connection, day: &str, code: &str) -> AppResult<Vec<MinutePoint>> {
    let mut stmt = conn.prepare(
        "SELECT minute, pct, amount, heat, pct_score, score, surge, up, down, limit_up, big_gain
         FROM sector_minute WHERE day=?1 AND code=?2 ORDER BY minute ASC",
    )?;
    let rows = stmt.query_map(params![day, code], |r| {
        Ok(MinutePoint {
            minute: r.get(0)?,
            pct: r.get(1)?,
            amount: r.get(2)?,
            heat: r.get(3)?,
            pct_score: r.get(4)?,
            score: r.get(5)?,
            surge: r.get(6)?,
            up: r.get(7)?,
            down: r.get(8)?,
            limit_up: r.get(9)?,
            big_gain: r.get(10)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn today_series(conn: &Connection, day: &str) -> AppResult<(Vec<MarketMinute>, HashMap<String, Vec<MinutePoint>>)> {
    let market = market_series(conn, day)?;
    let mut stmt = conn.prepare(
        "SELECT code, minute, pct, amount, heat, pct_score, score, surge, up, down, limit_up, big_gain
         FROM sector_minute WHERE day=?1 ORDER BY minute ASC",
    )?;
    let rows = stmt.query_map([day], |r| {
        Ok((
            r.get::<_, String>(0)?,
            MinutePoint {
                minute: r.get(1)?,
                pct: r.get(2)?,
                amount: r.get(3)?,
                heat: r.get(4)?,
                pct_score: r.get(5)?,
                score: r.get(6)?,
                surge: r.get(7)?,
                up: r.get(8)?,
                down: r.get(9)?,
                limit_up: r.get(10)?,
                big_gain: r.get(11)?,
            },
        ))
    })?;
    let mut map: HashMap<String, Vec<MinutePoint>> = HashMap::new();
    for row in rows {
        if let Ok((code, point)) = row {
            map.entry(code).or_default().push(point);
        }
    }
    Ok((market, map))
}

pub fn rank_views(views: &mut [SectorView]) {
    let heats: Vec<f64> = views.iter().map(|v| v.heat).collect();
    let pcts: Vec<f64> = views.iter().map(|v| v.pct_score).collect();
    let scores: Vec<f64> = views.iter().map(|v| v.score).collect();
    let surges: Vec<f64> = views.iter().map(|v| v.surge).collect();
    let hr = ranks_desc(&heats);
    let pr = ranks_desc(&pcts);
    let sr = ranks_desc(&scores);
    let ur = ranks_desc(&surges);
    for (i, v) in views.iter_mut().enumerate() {
        v.heat_rank = hr[i];
        v.pct_rank = pr[i];
        v.score_rank = sr[i];
        v.surge_rank = ur[i];
    }
}

/// 用指标结果补全视图（供实时链路与历史重算复用）。
pub fn merge_metric(view: &mut SectorView, m: &SectorMetric) {
    view.limit_up = m.limit_up;
    view.big_gain = m.big_gain;
    view.up_ratio = m.up_ratio;
    view.amount_delta_5m = m.amount_delta;
    view.amount_delta_ratio = m.amount_delta_ratio;
    view.heat = m.heat;
    view.heat_rank = m.heat_rank;
    view.pct_score = m.pct_score;
    view.pct_rank = m.pct_rank;
    view.score = m.score;
    view.score_rank = m.score_rank;
    view.surge = m.surge;
    view.surge_rank = m.surge_rank;
    view.delta_5m = m.delta_5m;
    view.persistence = m.persistence;
    view.persistence_class = m.persistence_class.clone();
    view.rank_slope = m.rank_slope;
    view.coverage = m.coverage.clone();
}

// ---------------- 自选 / 布局 / 概念索引 ----------------

pub fn list_watchlist(conn: &Connection) -> AppResult<Vec<serde_json::Value>> {
    let mut stmt = conn.prepare(
        "SELECT code, name, kind, group_name, sort_order, created_at FROM watchlist ORDER BY group_name, sort_order ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(serde_json::json!({
            "code": r.get::<_, String>(0)?,
            "name": r.get::<_, String>(1)?,
            "kind": r.get::<_, String>(2)?,
            "group": r.get::<_, String>(3)?,
            "sort": r.get::<_, i64>(4)?,
            "createdAt": r.get::<_, i64>(5)?,
        }))
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn add_watch(conn: &Connection, code: &str, name: &str, kind: &str, group: &str) -> AppResult<()> {
    let next: i64 = conn.query_row("SELECT COALESCE(MAX(sort_order),0)+1 FROM watchlist", [], |r| r.get(0))?;
    conn.execute(
        "INSERT INTO watchlist(code, name, kind, group_name, sort_order, created_at) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(code) DO UPDATE SET name=excluded.name, group_name=excluded.group_name",
        params![code, name, kind, group, next, crate::infra::now_ms()],
    )?;
    Ok(())
}

pub fn remove_watch(conn: &Connection, code: &str) -> AppResult<()> {
    conn.execute("DELETE FROM watchlist WHERE code=?1", [code])?;
    Ok(())
}

pub fn reorder_watch(conn: &Connection, codes: &[String]) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare("UPDATE watchlist SET sort_order=?1 WHERE code=?2")?;
        for (i, code) in codes.iter().enumerate() {
            stmt.execute(params![i as i64, code])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn save_layout(conn: &Connection, json: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO layout(id, json, updated_at) VALUES(1,?1,?2)
         ON CONFLICT(id) DO UPDATE SET json=excluded.json, updated_at=excluded.updated_at",
        params![json, crate::infra::now_ms()],
    )?;
    Ok(())
}

pub fn load_layout(conn: &Connection) -> AppResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT json FROM layout WHERE id=1")?;
    let v = stmt.query_row([], |r| r.get::<_, String>(0)).optional()?;
    Ok(v)
}

pub fn replace_concept_members(conn: &Connection, sector_code: &str, stocks: &[String]) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM concept_member WHERE sector_code=?1", [sector_code])?;
    {
        let mut stmt = tx.prepare("INSERT OR REPLACE INTO concept_member(sector_code, stock_code, updated_at) VALUES(?1,?2,?3)")?;
        let now = crate::infra::now_ms();
        for s in stocks {
            stmt.execute(params![sector_code, s, now])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn load_concept_members(conn: &Connection) -> AppResult<(HashMap<String, HashSet<String>>, HashSet<String>)> {
    let mut stmt = conn.prepare("SELECT sector_code, stock_code FROM concept_member")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
    let mut ready = HashSet::new();
    for row in rows.flatten() {
        map.entry(row.0.clone()).or_default().insert(row.1);
        ready.insert(row.0);
    }
    Ok((map, ready))
}

/// 删除 30 交易日之外的所有明细。
pub fn prune_old(conn: &mut Connection, retention_days: u32) -> AppResult<usize> {
    let mut stmt = conn.prepare("SELECT day FROM trading_day ORDER BY day DESC")?;
    let days: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .filter_map(|r| r.ok())
        .collect();
    drop(stmt);
    if days.len() <= retention_days as usize {
        return Ok(0);
    }
    let cutoff = days[retention_days as usize - 1].clone();
    let tx = conn.transaction()?;
    let mut deleted = 0usize;
    for table in ["sector_minute", "market_minute", "pool_member", "big_member", "event"] {
        deleted += tx.execute(&format!("DELETE FROM {table} WHERE day < ?1"), [&cutoff])?;
    }
    tx.execute("DELETE FROM trading_day WHERE day < ?1", [&cutoff])?;
    tx.commit()?;
    Ok(deleted)
}

pub fn vacuum(conn: &Connection) -> AppResult<()> {
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
    Ok(())
}

/// 读取某日封板成员（历史回放）。
pub fn pool_members_at(conn: &Connection, day: &str, minute: &str, pool: &str) -> AppResult<Vec<StockRow>> {
    let mut stmt = conn.prepare(
        "SELECT code, name, price, pct, first_time, last_time, open_count, seal_fund, industry, consecutive
         FROM pool_member WHERE day=?1 AND minute=?2 AND pool=?3 ORDER BY pct DESC",
    )?;
    let rows = stmt.query_map(params![day, minute, pool], |r| {
        Ok(StockRow {
            code: r.get(0)?,
            name: r.get(1)?,
            price: r.get(2)?,
            pct: r.get(3)?,
            amount: 0.0,
            limit_ratio: 0.1,
            limit_price: 0.0,
            is_st: false,
            industry: r.get(8)?,
            status: pool.to_string(),
            first_time: crate::normalize::hhmmss(r.get(4)?),
            last_time: crate::normalize::hhmmss(r.get(5)?),
            open_count: r.get(6)?,
            seal_fund: r.get(7)?,
            consecutive: r.get(9)?,
            stat: String::new(),
            turnover_rate: None,
            float_cap: None,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn count_of(conn: &Connection, table: &str, day: &str) -> AppResult<i64> {
    if !matches!(table, "sector_minute" | "event" | "market_minute") {
        return Err(AppError::other("非法表名"));
    }
    let sql = format!("SELECT COUNT(*) FROM {table} WHERE day=?1");
    let n: i64 = conn.query_row(&sql, [day], |r| r.get(0))?;
    Ok(n)
}
