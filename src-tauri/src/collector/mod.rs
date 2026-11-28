//! 采集调度层：轮转分页、限流、重试、熔断、分钟落盘、概念成分爬取、保留清理。

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::domain::views::SectorView;
use crate::domain::SectorKind;
use crate::infra::now_ms;
use crate::state::{compact_day, derive, events, session_of, AppState};
use crate::storage::dao;

pub fn start(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = run(app, state).await {
            tracing::error!("采集器异常退出: {e}");
        }
    });
}

struct Collector {
    app: AppHandle,
    state: Arc<AppState>,
    booted: bool,
    sector_cursor: [i32; 3],
    stock_cursor: i32,
    stock_pages: i32,
    last_pools: Instant,
    last_index: Instant,
    last_region: Instant,
    last_minute_check: String,
    last_concept: Instant,
    last_retention_check: Instant,
    last_emit: Instant,
    concept_cursor: usize,
}

pub async fn run(app: AppHandle, state: Arc<AppState>) -> anyhow::Result<()> {
    let mut c = Collector {
        app,
        state,
        booted: false,
        sector_cursor: [1, 1, 1],
        stock_cursor: 1,
        stock_pages: 60,
        last_pools: Instant::now() - Duration::from_secs(600),
        last_index: Instant::now() - Duration::from_secs(600),
        last_region: Instant::now() - Duration::from_secs(600),
        last_minute_check: String::new(),
        last_concept: Instant::now() - Duration::from_secs(600),
        last_retention_check: Instant::now(),
        last_emit: Instant::now(),
        concept_cursor: 0,
    };
    c.bootstrap().await;
    let mut ticker = tokio::time::interval(Duration::from_millis(700));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticker.tick().await;
        if let Err(e) = c.tick().await {
            tracing::warn!("采集 tick 失败: {e}");
        }
    }
}

impl Collector {
    /// 启动引导：日历 → 板块全量 → 全市场快照 → 涨停池 → 指数。
    async fn bootstrap(&mut self) {
        tracing::info!("开始启动引导采集");
        let cfg = self.state.cfg.read().clone();
        let closed = {
            let cache = self.state.cache.read();
            !session_of(&cache).is_trading
        };

        // 1) 交易日历
        match self.state.client.calendar().await {
            Ok(days) => {
                let mut cache = self.state.cache.write();
                cache.calendar = days.clone();
                cache.calendar_verified = true;
                tracing::info!("交易日历加载 {} 天", days.len());
            }
            Err(e) => {
                tracing::warn!("交易日历加载失败，退化工作日规则: {e}");
                let mut cache = self.state.cache.write();
                cache.calendar_verified = false;
            }
        }

        // 确定交易日
        let day = {
            let mut cache = self.state.cache.write();
            let s = session_of(&cache);
            cache.day = s.trading_day.clone();
            cache.day.clone()
        };

        // 2) 板块全量（三类）
        for kind in SectorKind::all() {
            let pages = match kind {
                SectorKind::Industry => 6,
                SectorKind::Concept => 7,
                SectorKind::Region => 1,
            };
            for pn in 1..=pages {
                match self.state.client.sector_page_boot(kind, pn).await {
                    Ok((items, total)) => {
                        if items.is_empty() {
                            break;
                        }
                        let mut cache = self.state.cache.write();
                        let map = cache.quotes_mut(kind);
                        for it in items {
                            map.insert(it.code.clone(), it);
                        }
                        let _ = total;
                    }
                    Err(e) => {
                        tracing::warn!("引导期板块 {} 第 {} 页失败: {e}", kind.as_str(), pn);
                        break;
                    }
                }
            }
        }

        // 3) 全市场快照（关闭状态也必须完成一轮，用于收盘统计）
        let mut pn = 1;
        loop {
            match self.state.client.stock_page_boot(pn).await {
                Ok((items, total)) => {
                    let mut cache = self.state.cache.write();
                    cache.stock_total = total;
                    let now = now_ms();
                    let trading = session_of(&cache).is_trading;
                    for mut s in items {
                        if let Some(old) = cache.stocks.get(&s.code) {
                            s.first_seal_at = if !old.is_sealed && s.is_sealed && trading {
                                Some(now)
                            } else {
                                old.first_seal_at
                            };
                        } else if s.is_sealed && trading {
                            s.first_seal_at = Some(now);
                        }
                        cache.stocks.insert(s.code.clone(), s);
                    }
                    self.stock_pages = ((total + 99) / 100).max(1);
                    if pn >= self.stock_pages {
                        break;
                    }
                    pn += 1;
                }
                Err(e) => {
                    tracing::warn!("引导期全市场快照第 {} 页失败: {e}", pn);
                    break;
                }
            }
        }

        // 4) 涨停池
        let _ = self.refresh_pools(&day).await;
        // 5) 指数
        let _ = self.refresh_indexes().await;
        // 6) 当日历史序列（重启续接）
        {
            let (market, series) = {
                let conn = self.state.db.reader().ok();
                match conn {
                    Some(conn) => dao::today_series(&conn, &day).unwrap_or_default(),
                    None => (Vec::new(), std::collections::HashMap::new()),
                }
            };
            let mut cache = self.state.cache.write();
            if !market.is_empty() {
                cache.market_hist = market;
            }
            if !series.is_empty() {
                cache.minute_hist = series;
            }
        }

        // 7) 概念成分索引
        match self.state.db.reader() {
            Ok(conn) => {
                if let Ok((map, ready)) = dao::load_concept_members(&conn) {
                    let mut cache = self.state.cache.write();
                    cache.concept_map = map;
                    cache.concept_ready = ready;
                }
            }
            Err(e) => tracing::warn!("加载概念成分索引失败: {e}"),
        }

        self.recompute({
            let cache = self.state.cache.read();
            !session_of(&cache).is_trading
        });
        self.booted = true;
        tracing::info!("启动引导完成，交易日 {}，缓存板块 {} 个", day, {
            let c = self.state.cache.read();
            c.industry.len() + c.concept.len() + c.region.len()
        });
        let _ = closed;

        // 首次落盘（收盘快照也要有一条历史）
        self.snapshot_minute_now();
        self.emit_tick();
        let _ = cfg;
    }

    async fn refresh_pools(&mut self, day: &str) -> anyhow::Result<()> {
        let day_compact = compact_day(day);
        let pools = self.state.client.pools(&day_compact, day).await?;
        {
            let mut cache = self.state.cache.write();
            cache.pools.sealed = pools.sealed;
            cache.pools.broken = pools.broken;
            cache.pools.limit_down = pools.limit_down;
            cache.pools.sealed_total = pools.sealed_total;
            cache.pools.broken_total = pools.broken_total;
            cache.pools.limit_down_total = pools.limit_down_total;
            cache.pools.ok_sealed = true;
            cache.pools.ok_broken = true;
            cache.pools.ok_limit_down = true;
            cache.pools.fetched_at = now_ms();
        }
        let trading = {
            let cache = self.state.cache.read();
            session_of(&cache).is_trading
        };
        if trading {
            events::on_pools(&mut self.state.cache.write());
        }
        self.last_pools = Instant::now();
        Ok(())
    }

    async fn refresh_indexes(&mut self) -> anyhow::Result<()> {
        let list = self.state.client.indexes().await?;
        if !list.is_empty() {
            let mut cache = self.state.cache.write();
            cache.indexes = list;
        }
        self.last_index = Instant::now();
        Ok(())
    }

    async fn tick(&mut self) -> anyhow::Result<()> {
        let cfg = self.state.cfg.read().clone();
        let session = {
            let cache = self.state.cache.read();
            session_of(&cache)
        };
        let trading = session.is_trading || session.phase == "auction";
        let manual = self.state.manual_refresh.swap(false, Ordering::Relaxed);

        if !trading && !manual && !cfg.network.poll_when_closed {
            // 非交易时段：仅维护分钟边界与保留策略
            self.minute_check(&session);
            self.maybe_retention();
            return Ok(());
        }

        if manual {
            tracing::info!("手动刷新触发：完整扫描全部板块与全市场");
            self.state.refreshing.store(true, Ordering::Relaxed);
            for kind in SectorKind::all() {
                let pages = match kind {
                    SectorKind::Industry => 6,
                    SectorKind::Concept => 7,
                    SectorKind::Region => 1,
                };
                for pn in 1..=pages {
                    if let Ok((items, total)) = self.state.client.sector_page(kind, pn).await {
                        if items.is_empty() {
                            break;
                        }
                        let mut cache = self.state.cache.write();
                        let map = cache.quotes_mut(kind);
                        for it in items {
                            map.insert(it.code.clone(), it);
                        }
                        let _ = total;
                    }
                }
            }
            let mut pn = 1;
            loop {
                if let Ok((items, total)) = self.state.client.stock_page(pn).await {
                    let mut cache = self.state.cache.write();
                    cache.stock_total = total;
                    let now = now_ms();
                    let trading = session_of(&cache).is_trading;
                    for mut s in items {
                        if let Some(old) = cache.stocks.get(&s.code) {
                            s.first_seal_at = if !old.is_sealed && s.is_sealed && trading {
                                Some(now)
                            } else {
                                old.first_seal_at
                            };
                        } else if s.is_sealed && trading {
                            s.first_seal_at = Some(now);
                        }
                        cache.stocks.insert(s.code.clone(), s);
                    }
                    self.stock_pages = ((total + 99) / 100).max(1);
                    if pn >= self.stock_pages {
                        break;
                    }
                } else {
                    break;
                }
                pn += 1;
            }
            let _ = self.refresh_pools(&session.trading_day).await;
            let _ = self.refresh_indexes().await;
            self.state.refreshing.store(false, Ordering::Relaxed);
            self.recompute(true);
        }

        if !trading {
            self.minute_check(&session);
            self.maybe_retention();
            return Ok(());
        }

        // 板块分页轮转（每 tick 各抓 1 页，行业 6 页≈5s、概念 7 页≈6s）
        for (idx, kind) in [SectorKind::Industry, SectorKind::Concept].iter().enumerate() {
            let pages = if *kind == SectorKind::Industry { 6 } else { 7 };
            let pn = self.sector_cursor[idx];
            match self.state.client.sector_page(*kind, pn).await {
                Ok((items, total)) => {
                    let mut cache = self.state.cache.write();
                    let map = cache.quotes_mut(*kind);
                    for it in items {
                        map.insert(it.code.clone(), it);
                    }
                    let _ = total;
                }
                Err(e) => tracing::warn!("板块 {} 第 {} 页失败: {e}", kind.as_str(), pn),
            }
            self.sector_cursor[idx] = if pn >= pages { 1 } else { pn + 1 };
        }
        if self.last_region.elapsed().as_secs() >= 30 {
            if let Ok((items, _)) = self.state.client.sector_page(SectorKind::Region, 1).await {
                let mut cache = self.state.cache.write();
                let map = cache.quotes_mut(SectorKind::Region);
                for it in items {
                    map.insert(it.code.clone(), it);
                }
            }
            self.last_region = Instant::now();
        }

        // 全市场滚动扫描
        let pages_per_tick = cfg.network.sweep_pages_per_tick as i32;
        for _ in 0..pages_per_tick {
            let pn = self.stock_cursor;
            match self.state.client.stock_page(pn).await {
                Ok((items, total)) => {
                    let mut cache = self.state.cache.write();
                    cache.stock_total = total;
                    let now = now_ms();
                    let trading = session_of(&cache).is_trading;
                    for mut s in items {
                        if let Some(old) = cache.stocks.get(&s.code) {
                            s.first_seal_at = if !old.is_sealed && s.is_sealed && trading {
                                Some(now)
                            } else {
                                old.first_seal_at
                            };
                        } else if s.is_sealed && trading {
                            s.first_seal_at = Some(now);
                        }
                        cache.stocks.insert(s.code.clone(), s);
                    }
                    self.stock_pages = ((total + 99) / 100).max(1);
                }
                Err(e) => tracing::warn!("全市场快照第 {} 页失败: {e}", pn),
            }
            self.stock_cursor = if pn >= self.stock_pages { 1 } else { pn + 1 };
        }

        // 涨停池 / 指数
        if self.last_pools.elapsed().as_millis() as u64 >= cfg.network.pool_interval_ms {
            let _ = self.refresh_pools(&session.trading_day).await;
        }
        if self.last_index.elapsed().as_millis() as u64 >= cfg.network.index_interval_ms {
            let _ = self.refresh_indexes().await;
        }

        self.recompute(false);
        self.minute_check(&session);
        self.maybe_concept_crawl(&cfg).await;
        self.maybe_retention();
        if self.last_emit.elapsed().as_millis() >= 500 {
            self.emit_tick();
        }
        Ok(())
    }

    fn recompute(&self, closed: bool) {
        let cfg = self.state.cfg.read().clone();
        let degraded = self.state.health.any_circuit_open();
        {
            let mut cache = self.state.cache.write();
            let now = now_ms();
            if closed {
                cache.stock_sweep_age_ms = 0;
            } else if cache.stock_total > 0 && !cache.stocks.is_empty() {
                let oldest = cache.stocks.values().map(|s| s.last_seen).min().unwrap_or(now);
                cache.stock_sweep_age_ms = (now - oldest).max(0);
            }
            derive::recompute(&mut cache, &cfg, now, closed, degraded);
        }
        self.state.bump_version();
    }

    fn minute_check(&mut self, session: &crate::domain::views::SessionInfo) {
        let minute = chrono::Local::now().format("%H:%M").to_string();
        if !session.is_trading {
            // 收盘/午休/盘前不生成分钟点，避免把 18:00、18:01… 写进历史
            self.last_minute_check = minute;
            return;
        }
        if minute == self.last_minute_check {
            return;
        }
        let first = self.last_minute_check.is_empty();
        self.last_minute_check = minute.clone();
        if first {
            let mut cache = self.state.cache.write();
            cache.last_minute = minute;
            return;
        }
        {
            let mut cache = self.state.cache.write();
            if cache.day != session.trading_day {
                cache.day = session.trading_day.clone();
            }
            cache.last_minute = minute.clone();
        }
        self.snapshot_minute(&minute);
    }

    /// 立刻落一条分钟快照（启动 / 手动刷新后）。
    fn snapshot_minute_now(&mut self) {
        let session = {
            let cache = self.state.cache.read();
            crate::state::session_of(&cache)
        };
        let minute = if session.phase == "closed" || session.phase == "preopen" {
            // 非交易时段启动时，收盘快照归到 15:00，而不是当前启动时刻
            "15:00".to_string()
        } else {
            chrono::Local::now().format("%H:%M").to_string()
        };
        {
            let mut cache = self.state.cache.write();
            cache.last_minute = minute.clone();
            events::on_minute(&mut cache, &minute, &self.state.cfg.read());
        }
        self.snapshot_minute(&minute);
    }

    fn snapshot_minute(&mut self, minute: &str) {
        let cfg = self.state.cfg.read().clone();
        let day = {
            let cache = self.state.cache.read();
            cache.day.clone()
        };
        let views: Vec<SectorView> = {
            let cache = self.state.cache.read();
            cache.views.values().cloned().collect()
        };
        let (market, sealed, broken, big_rows) = {
            let cache = self.state.cache.read();
            let big_rows: Vec<(String, String, f64, f64, String)> = cache
                .stocks
                .values()
                .filter(|s| s.pct >= cfg.metrics.big_gain_threshold)
                .map(|s| (s.code.clone(), s.name.clone(), s.pct, s.amount, s.industry.clone()))
                .collect();
            (cache.market.clone(), cache.pools.sealed.clone(), cache.pools.broken.clone(), big_rows)
        };
        let write_big = minute.ends_with('0') || minute.ends_with('5');
        let saved_events: Vec<crate::domain::Event> = {
            let cache = self.state.cache.read();
            cache.events.iter().filter(|e| e.minute == minute).cloned().collect()
        };

        let mut writer = self.state.db_writer.lock();
        let batch = dao::MinuteBatch {
            day: &day,
            minute,
            sectors: &views,
            market: &market,
            sealed: &sealed,
            broken: &broken,
            big_rows: &big_rows,
            write_big,
        };
        match dao::write_minute(&mut *writer, &batch) {
            Ok(n) => {
                tracing::debug!("分钟 {} 落盘 {} 条板块采样", minute, n);
            }
            Err(e) => {
                tracing::error!("分钟落盘失败: {e}");
                *self.state.last_error.write() = Some(format!("落盘失败: {e}"));
            }
        }
        let _ = dao::insert_events(&writer, &saved_events);
        let _ = dao::upsert_day(&writer, &day, true, "");
        drop(writer);
    }

    async fn maybe_concept_crawl(&mut self, cfg: &crate::config::AppConfig) {
        if (self.last_concept.elapsed().as_millis() as u64) < cfg.network.concept_interval_ms {
            return;
        }
        self.last_concept = Instant::now();
        let batch = cfg.network.concept_batch;
        let candidates: Vec<(String, String, f64)> = {
            let cache = self.state.cache.read();
            let mut list: Vec<(String, String, f64)> = cache
                .concept
                .values()
                .map(|q| (q.code.clone(), q.name.clone(), q.amount))
                .collect();
            list.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
            list.truncate(120);
            list
        };
        if candidates.is_empty() {
            return;
        }
        for i in 0..batch {
            let idx = (self.concept_cursor + i) % candidates.len();
            let (code, _name, _) = candidates[idx].clone();
            let mut members: Vec<String> = Vec::new();
            let mut pn = 1;
            loop {
                match self.state.client.sector_members(&code, pn).await {
                    Ok((items, total)) => {
                        for it in items {
                            members.push(it.code);
                        }
                        if pn * 100 >= total || members.len() >= total as usize {
                            break;
                        }
                        pn += 1;
                        if pn > 6 {
                            break;
                        }
                    }
                    Err(e) => {
                        tracing::warn!("概念 {} 成分股抓取失败: {e}", code);
                        break;
                    }
                }
            }
            if !members.is_empty() {
                let mut set = HashSet::new();
                for m in &members {
                    set.insert(m.clone());
                }
                {
                    let mut cache = self.state.cache.write();
                    cache.concept_map.insert(code.clone(), set);
                    cache.concept_ready.insert(code.clone());
                }
                let writer = self.state.db_writer.lock();
                if let Err(e) = dao::replace_concept_members(&writer, &code, &members) {
                    tracing::warn!("概念成分索引写入失败: {e}");
                }
            }
        }
        self.concept_cursor = (self.concept_cursor + batch) % candidates.len();
    }

    fn maybe_retention(&mut self) {
        if self.last_retention_check.elapsed().as_secs() < 300 {
            return;
        }
        self.last_retention_check = Instant::now();
        let cfg = self.state.cfg.read().clone();
        let now = chrono::Local::now();
        if now.format("%H").to_string().parse::<u32>().unwrap_or(0) != cfg.storage.cleanup_hour
            || now.format("%M").to_string().parse::<u32>().unwrap_or(0) < cfg.storage.cleanup_minute
        {
            return;
        }
        let mut writer = self.state.db_writer.lock();
        match dao::prune_old(&mut *writer, cfg.storage.retention_days) {
            Ok(n) if n > 0 => tracing::info!("清理 {} 条超出保留期的数据", n),
            Err(e) => tracing::warn!("历史清理失败: {e}"),
            _ => {}
        }
        let _ = dao::vacuum(&writer);
    }

    fn emit_tick(&mut self) {
        self.last_emit = Instant::now();
        let version = self.state.version.load(Ordering::Relaxed);
        let payload = serde_json::json!({
            "version": version,
            "updatedAt": now_ms(),
            "degraded": self.state.cache.read().degraded,
        });
        let _ = self.app.emit("market-tick", payload);
    }
}
