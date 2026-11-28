//! 应用状态与行情缓存。
//!
//! 缓存层是 UI 与采集层之间唯一的共享数据面：UI 只读缓存与事件，
//! 采集层只写缓存，不知道 UI 的存在。

pub mod derive;
pub mod events;
pub mod snapshot;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;

use parking_lot::{Mutex, RwLock};
use rusqlite::Connection;

use crate::config::AppConfig;
use crate::datasource::eastmoney::Eastmoney;
use crate::storage::dao;
use crate::domain::views::{BumpPoint, MarketMinute, SessionInfo, SectorView};
use crate::domain::{Event, IndexQuote, MarketStats, MinutePoint, PoolStock, SectorQuote, SectorKind, StockQuote};
use crate::error::AppResult;
use crate::infra::{now_ms, Gate, Health, Throttle};
use crate::metrics::SectorMetric;
use crate::storage::Db;

/// 涨停 / 炸板 / 跌停池缓存 + 是否成功刷新标记。
#[derive(Default, Clone)]
pub struct PoolsCache {
    pub sealed: Vec<PoolStock>,
    pub broken: Vec<PoolStock>,
    pub limit_down: Vec<PoolStock>,
    pub sealed_total: i32,
    pub broken_total: i32,
    pub limit_down_total: i32,
    pub ok_sealed: bool,
    pub ok_broken: bool,
    pub ok_limit_down: bool,
    pub fetched_at: i64,
}

/// 行情内存快照。
pub struct MarketCache {
    pub day: String,
    pub calendar: Vec<String>,
    pub calendar_verified: bool,
    pub industry: HashMap<String, SectorQuote>,
    pub concept: HashMap<String, SectorQuote>,
    pub region: HashMap<String, SectorQuote>,
    pub views: HashMap<String, SectorView>,
    pub metrics: HashMap<String, SectorMetric>,
    pub stocks: HashMap<String, StockQuote>,
    pub stock_total: i32,
    pub stock_sweep_age_ms: i64,
    pub pools: PoolsCache,
    pub indexes: Vec<IndexQuote>,
    pub market: MarketStats,
    pub events: VecDeque<Event>,
    pub event_seq: i64,
    pub bump: VecDeque<BumpPoint>,
    pub rank_hist: HashMap<String, Vec<usize>>,
    pub surge_hist: HashMap<String, Vec<f64>>,
    pub minute_hist: HashMap<String, Vec<MinutePoint>>,
    pub market_hist: Vec<MarketMinute>,
    pub last_minute: String,
    pub updated_at: i64,
    pub version: u64,
    pub degraded: bool,
    pub degraded_reason: Option<String>,
    /// 已见过的涨停/炸板代码（用于「首触板 / 封板 / 炸板」事件去重）
    pub seen_pool: HashSet<String>,
    pub concept_map: HashMap<String, HashSet<String>>,
    pub concept_ready: HashSet<String>,
}

impl Default for MarketCache {
    fn default() -> Self {
        MarketCache {
            day: String::new(),
            calendar: Vec::new(),
            calendar_verified: false,
            industry: HashMap::new(),
            concept: HashMap::new(),
            region: HashMap::new(),
            views: HashMap::new(),
            metrics: HashMap::new(),
            stocks: HashMap::new(),
            stock_total: 0,
            stock_sweep_age_ms: 0,
            pools: PoolsCache::default(),
            indexes: Vec::new(),
            market: MarketStats::default(),
            events: VecDeque::new(),
            event_seq: 0,
            bump: VecDeque::new(),
            rank_hist: HashMap::new(),
            surge_hist: HashMap::new(),
            minute_hist: HashMap::new(),
            market_hist: Vec::new(),
            last_minute: String::new(),
            updated_at: 0,
            version: 0,
            degraded: false,
            degraded_reason: None,
            seen_pool: HashSet::new(),
            concept_map: HashMap::new(),
            concept_ready: HashSet::new(),
        }
    }
}

impl MarketCache {
    pub fn quotes(&self, kind: SectorKind) -> &HashMap<String, SectorQuote> {
        match kind {
            SectorKind::Industry => &self.industry,
            SectorKind::Concept => &self.concept,
            SectorKind::Region => &self.region,
        }
    }

    pub fn quotes_mut(&mut self, kind: SectorKind) -> &mut HashMap<String, SectorQuote> {
        match kind {
            SectorKind::Industry => &mut self.industry,
            SectorKind::Concept => &mut self.concept,
            SectorKind::Region => &mut self.region,
        }
    }

    pub fn views_of(&self, kind: SectorKind) -> Vec<SectorView> {
        let prefix = match kind {
            SectorKind::Industry => "industry",
            SectorKind::Concept => "concept",
            SectorKind::Region => "region",
        };
        self.views
            .values()
            .filter(|v| v.kind == prefix)
            .cloned()
            .collect()
    }
}

/// 全局应用状态（Tauri managed state）。
pub struct AppState {
    pub dir: PathBuf,
    pub log_dir: PathBuf,
    pub cfg: Arc<RwLock<AppConfig>>,
    pub cache: RwLock<MarketCache>,
    pub db: Db,
    pub db_writer: Mutex<Connection>,
    pub health: Arc<Health>,
    pub throttle: Arc<Throttle>,
    pub gate: Gate,
    pub client: Eastmoney,
    pub version: AtomicU64,
    pub started_at: i64,
    pub manual_refresh: AtomicBool,
    pub refreshing: AtomicBool,
    pub last_error: RwLock<Option<String>>,
}

impl AppState {
    pub fn new(dir: PathBuf) -> AppResult<Arc<AppState>> {
        std::fs::create_dir_all(&dir)?;
        let log_dir = dir.join("logs");
        std::fs::create_dir_all(&log_dir)?;
        let cfg = AppConfig::load(&dir);
        let db_path = crate::storage::db_path(&dir, cfg.storage.db_path.as_deref());
        let db = Db::open(&db_path)?;
        let writer = db.writer()?;
        let cfg = Arc::new(RwLock::new(cfg));
        let health = Arc::new(Health::default());
        let throttle = Arc::new(Throttle::default());
        let gate: Gate = Arc::new(tokio::sync::Semaphore::new(4));
        let client = Eastmoney::new(cfg.clone(), health.clone(), throttle.clone(), gate.clone());
        let mut cache = MarketCache::default();
        if let Ok(conn) = db.reader() {
            if let Ok(Some((day, market, views))) = dao::last_snapshot(&conn) {
                cache.day = day;
                cache.market = market;
                for mut v in views {
                    // 预热快照只用于展示静态行情；异动分必须由当前交易时段重算，避免把昨日 M 伪装成盘中异动
                    v.surge = 0.0;
                    v.surge_rank = 0;
                    cache.views.insert(v.code.clone(), v);
                }
                cache.updated_at = now_ms();
                tracing::info!("已加载本地快照：{} 个板块", cache.views.len());
            }
        }
        Ok(Arc::new(AppState {
            dir,
            log_dir,
            cfg,
            cache: RwLock::new(cache),
            db,
            db_writer: Mutex::new(writer),
            health,
            throttle,
            gate,
            client,
            version: AtomicU64::new(0),
            started_at: now_ms(),
            manual_refresh: AtomicBool::new(false),
            refreshing: AtomicBool::new(false),
            last_error: RwLock::new(None),
        }))
    }

    pub fn bump_version(&self) {
        self.version.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn request_refresh(&self) {
        self.manual_refresh.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// 交易时段与当前交易日。
pub fn session_of(cache: &MarketCache) -> SessionInfo {
    let now = chrono::Local::now();
    let today = now.format("%Y-%m-%d").to_string();
    let weekday = now.format("%w").to_string();
    let is_weekday = !matches!(weekday.as_str(), "0" | "6");
    let in_calendar = cache.calendar.iter().any(|d| d == &today);

    let (trading_day, verified, is_trading_day, note) = if in_calendar {
        (today.clone(), true, true, String::new())
    } else if is_weekday {
        (
            today.clone(),
            false,
            true,
            "日历未验证（按工作日推断，可能为节假日）".to_string(),
        )
    } else {
        let last = cache
            .calendar
            .iter()
            .rev()
            .find(|d| d.as_str() <= today.as_str())
            .cloned()
            .unwrap_or_else(|| today.clone());
        (last, true, false, "非交易日 · 展示最近交易日收盘快照".to_string())
    };

    let phase = if !is_trading_day {
        crate::normalize::SessionPhase::Closed
    } else {
        crate::normalize::phase_at(
            now.format("%H").to_string().parse().unwrap_or(0),
            now.format("%M").to_string().parse().unwrap_or(0),
            now.format("%S").to_string().parse().unwrap_or(0),
        )
    };

    SessionInfo {
        phase: phase_label_key(phase).to_string(),
        label: phase.label().to_string(),
        is_trading: phase.is_trading(),
        trading_day,
        calendar_verified: verified,
        note,
        server_time: now.format("%Y-%m-%d %H:%M:%S").to_string(),
    }
}

fn phase_label_key(p: crate::normalize::SessionPhase) -> &'static str {
    use crate::normalize::SessionPhase::*;
    match p {
        PreOpen => "preopen",
        Auction => "auction",
        Morning => "morning",
        Lunch => "lunch",
        Afternoon => "afternoon",
        Closed => "closed",
    }
}

/// 交易日字符串（无分隔符），用于涨停池 date 参数。
pub fn compact_day(day: &str) -> String {
    day.replace('-', "")
}
