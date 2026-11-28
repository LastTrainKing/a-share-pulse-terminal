//! 领域模型：所有跨层传递的数据结构在此集中定义。
//!
//! 约定：
//! - 上行（数据源）结构使用 `*Quote` / `PoolStock` 等原始语义；
//! - 下行（UI）结构统一 `camelCase` 序列化，并携带 `Meta` 元数据，
//!   供界面区分「实时 / 延迟 / 收盘快照 / 陈旧 / 估算」五种状态。

use serde::{Deserialize, Serialize};

pub mod views;
pub use views::StockRow;

/// 板块类型。`fs` 为东方财富板块列表的筛选参数（实测定稿）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SectorKind {
    Industry,
    Concept,
    Region,
}

impl SectorKind {
    pub fn fs(self) -> &'static str {
        match self {
            SectorKind::Industry => "m:90+t:2",
            SectorKind::Concept => "m:90+t:3",
            SectorKind::Region => "m:90+t:1",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SectorKind::Industry => "industry",
            SectorKind::Concept => "concept",
            SectorKind::Region => "region",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SectorKind::Industry => "行业",
            SectorKind::Concept => "概念",
            SectorKind::Region => "地域",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "industry" => Some(SectorKind::Industry),
            "concept" => Some(SectorKind::Concept),
            "region" => Some(SectorKind::Region),
            _ => None,
        }
    }

    pub fn all() -> [SectorKind; 3] {
        [SectorKind::Industry, SectorKind::Concept, SectorKind::Region]
    }
}

/// 数据状态标签。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataStatus {
    /// 实时（交易时段内、采集新鲜）
    Live,
    /// 延迟（采集超过一个周期但仍在容忍范围内）
    Delayed,
    /// 收盘快照（非交易时段，展示最近交易日的收盘数据）
    Closed,
    /// 陈旧（数据源异常，保留最后有效快照，禁止伪装成实时）
    Stale,
    /// 估算（由本地模型推算，非数据源直接字段）
    Estimated,
}

impl DataStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DataStatus::Live => "live",
            DataStatus::Delayed => "delayed",
            DataStatus::Closed => "closed",
            DataStatus::Stale => "stale",
            DataStatus::Estimated => "estimated",
        }
    }
}

/// 每条数据必须携带的元数据。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub source: String,
    /// 本机接收时间（epoch ms）
    pub fetch_time: i64,
    /// 行情时间（epoch ms，数据源未提供时为空）
    pub quote_time: Option<i64>,
    pub is_valid: bool,
    pub is_delayed: bool,
    pub is_estimated: bool,
    /// 非交易时段收盘快照
    pub is_closed_snapshot: bool,
    /// 数据年龄（毫秒）
    pub age_ms: i64,
    pub status: String,
}

impl Meta {
    pub fn now(source: &str) -> Self {
        let t = chrono::Local::now().timestamp_millis();
        Meta {
            source: source.to_string(),
            fetch_time: t,
            quote_time: None,
            is_valid: true,
            is_delayed: false,
            is_estimated: false,
            is_closed_snapshot: false,
            age_ms: 0,
            status: DataStatus::Live.as_str().to_string(),
        }
    }

    pub fn with_status(mut self, status: DataStatus) -> Self {
        self.status = status.as_str().to_string();
        self.is_closed_snapshot = matches!(status, DataStatus::Closed);
        self.is_delayed = matches!(status, DataStatus::Delayed | DataStatus::Stale);
        self
    }

    pub fn age(&self, now: i64) -> i64 {
        (now - self.fetch_time).max(0)
    }
}

/// 板块原始行情（数据源适配层输出，尚未计算热度）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SectorQuote {
    pub code: String,
    pub name: String,
    pub kind: SectorKind,
    pub pct: f64,
    pub amount: f64,
    pub up: i64,
    pub down: i64,
    pub flat: i64,
    pub lead_name: String,
    pub lead_code: String,
    pub lead_pct: f64,
    /// 数据源主力净流入（f62），仅作「数据源资金流」标注，绝不与自算活跃度混用
    pub main_inflow: Option<f64>,
    pub price: f64,
    /// 本机接收时间（毫秒），用于计算数据年龄
    pub fetched_at: i64,
}

/// 个股行情快照（全市场滚动扫描累积）。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StockQuote {
    pub code: String,
    pub name: String,
    pub market: i32,
    pub price: f64,
    pub pct: f64,
    pub amount: f64,
    pub high: f64,
    pub prev_close: f64,
    pub open: f64,
    pub industry: String,
    /// 涨停幅度（0.10 / 0.20 / 0.30 / 0.05）
    pub limit_ratio: f64,
    pub limit_price: f64,
    pub is_st: bool,
    pub is_sealed: bool,
    pub has_touched: bool,
    /// 首封时间（本机观察到首次封板的时间戳 ms）
    pub first_seal_at: Option<i64>,
    pub last_seen: i64,
    pub source: String,
}

/// 涨停 / 炸板 / 触板池成员。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PoolStock {
    pub code: String,
    pub name: String,
    pub market: i32,
    pub price: f64,
    pub pct: f64,
    pub amount: f64,
    /// 涨停价
    pub limit_price: f64,
    /// 首次封板时间 HHMMSS
    pub first_time: i32,
    pub last_time: i32,
    pub open_count: i32,
    pub seal_fund: Option<f64>,
    pub turnover_rate: Option<f64>,
    pub float_cap: Option<f64>,
    pub consecutive: i32,
    pub stat: String,
    pub industry: String,
    pub status: String,
}

/// 指数行情。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IndexQuote {
    pub code: String,
    pub name: String,
    pub price: f64,
    pub pct: f64,
    pub change: f64,
    pub amount: f64,
}

/// 市场事件。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: i64,
    pub ts: i64,
    pub day: String,
    pub minute: String,
    pub kind: String,
    pub level: String,
    pub object_code: String,
    pub object_name: String,
    pub before: f64,
    pub after: f64,
    pub text: String,
    pub source: String,
}

/// 一个分钟采样点（板块或市场）。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MinutePoint {
    pub minute: String,
    pub pct: f64,
    pub amount: f64,
    pub heat: f64,
    pub pct_score: f64,
    pub score: f64,
    pub surge: f64,
    pub up: i64,
    pub down: i64,
    pub limit_up: i64,
    pub big_gain: i64,
}

/// 交易日历信息。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub days: Vec<String>,
    pub verified: bool,
    pub note: String,
}

/// 交易时段枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionPhase {
    PreOpen,
    Auction,
    Morning,
    Lunch,
    Afternoon,
    Closed,
}

impl SessionPhase {
    pub fn label(self) -> &'static str {
        match self {
            SessionPhase::PreOpen => "盘前",
            SessionPhase::Auction => "集合竞价",
            SessionPhase::Morning => "交易中",
            SessionPhase::Lunch => "午间休市",
            SessionPhase::Afternoon => "交易中",
            SessionPhase::Closed => "已收盘",
        }
    }

    pub fn is_trading(self) -> bool {
        matches!(self, SessionPhase::Morning | SessionPhase::Afternoon)
    }

    pub fn is_live_ish(self) -> bool {
        matches!(
            self,
            SessionPhase::Auction | SessionPhase::Morning | SessionPhase::Afternoon
        )
    }
}

/// 采集健康度。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthDto {
    pub class: String,
    pub label: String,
    pub ok: bool,
    pub consecutive_failures: u32,
    pub circuit_open: bool,
    pub last_latency_ms: u32,
    pub last_error: Option<String>,
    pub last_ok_at: Option<i64>,
    pub requests: u64,
    pub failures: u64,
}

/// 市场统计（驾驶舱核心数字）。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MarketStats {
    pub up: i64,
    pub down: i64,
    pub flat: i64,
    pub limit_up: i64,
    pub limit_down: i64,
    pub broken: i64,
    pub touched: i64,
    pub high5: i64,
    pub high8: i64,
    pub amount: f64,
    pub scanned: i64,
    pub total: i64,
    /// 扫描覆盖率 0~1
    pub coverage: f64,
    pub scan_age_ms: i64,
}
