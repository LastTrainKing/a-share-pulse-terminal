//! 下行视图模型：前端直接消费的 DTO（camelCase 序列化）。

use serde::{Deserialize, Serialize};

use super::{Event, HealthDto, IndexQuote, MarketStats, Meta, MinutePoint};

/// 板块完整视图（含热度、涨幅分、异动分、持续性）。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SectorView {
    pub code: String,
    pub name: String,
    pub kind: String,
    pub pct: f64,
    pub price: f64,
    pub amount: f64,
    pub up: i64,
    pub down: i64,
    pub flat: i64,
    pub up_ratio: f64,
    pub lead_name: String,
    pub lead_code: String,
    pub lead_pct: f64,
    /// 数据源主力净流入（独立标注，不与估算活跃度混用）
    pub main_inflow: Option<f64>,
    pub limit_up: i64,
    pub big_gain: i64,
    /// 涨停/大涨计数覆盖率：full=成分股已建索引；partial=部分；none=未覆盖
    pub coverage: String,
    pub amount_delta_5m: f64,
    pub amount_delta_ratio: f64,
    pub heat: f64,
    pub heat_rank: usize,
    pub pct_score: f64,
    pub pct_rank: usize,
    pub score: f64,
    pub score_rank: usize,
    pub surge: f64,
    pub surge_rank: usize,
    pub delta_5m: i64,
    pub persistence: f64,
    pub persistence_class: String,
    /// 热度变化（近 5 分钟排名 delta，正=上升）
    pub rank_slope: f64,
    pub meta: Meta,
}

/// 榜单行（驾驶舱 TOP 榜）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankRow {
    pub rank: usize,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub pct: f64,
    pub heat: f64,
    pub score: f64,
    pub amount: f64,
    pub limit_up: i64,
    pub big_gain: i64,
    pub lead_name: String,
    pub delta: i64,
    pub surge: f64,
}

/// 六张 TOP 榜单。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TopLists {
    pub industry_heat: Vec<RankRow>,
    pub concept_heat: Vec<RankRow>,
    pub industry_pct: Vec<RankRow>,
    pub concept_pct: Vec<RankRow>,
    pub amount_surge: Vec<RankRow>,
    pub surge_5m: Vec<RankRow>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BumpRow {
    pub code: String,
    pub name: String,
    pub rank: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BumpPoint {
    pub minute: String,
    pub rows: Vec<BumpRow>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub phase: String,
    pub label: String,
    pub is_trading: bool,
    pub trading_day: String,
    pub calendar_verified: bool,
    pub note: String,
    pub server_time: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CockpitDto {
    pub market: MarketStats,
    pub indexes: Vec<IndexQuote>,
    pub lists: TopLists,
    pub persistence: Vec<SectorView>,
    pub bump: Vec<BumpPoint>,
    pub events: Vec<Event>,
    pub session: SessionInfo,
    pub health: Vec<HealthDto>,
    pub updated_at: i64,
    pub version: u64,
    pub degraded: bool,
    pub degraded_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockRow {
    pub code: String,
    pub name: String,
    pub price: f64,
    pub pct: f64,
    pub amount: f64,
    pub limit_ratio: f64,
    pub limit_price: f64,
    pub is_st: bool,
    pub industry: String,
    pub status: String,
    pub first_time: String,
    pub last_time: String,
    pub open_count: i32,
    pub seal_fund: Option<f64>,
    pub consecutive: i32,
    pub stat: String,
    pub turnover_rate: Option<f64>,
    pub float_cap: Option<f64>,
}

/// 涨停专题（封板 / 炸板 / 触板未封）。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TopicsDto {
    pub sealed: Vec<StockRow>,
    pub broken: Vec<StockRow>,
    pub touched: Vec<StockRow>,
    pub sealed_count: i64,
    pub broken_count: i64,
    pub touched_count: i64,
    pub limit_down_count: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BigGainDto {
    pub rows: Vec<StockRow>,
    pub groups: Vec<GroupRow>,
    pub threshold: f64,
    pub count: i64,
    pub sealed_count: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub name: String,
    pub count: i64,
    pub limit_up: i64,
    pub pct: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurgeDto {
    pub rows: Vec<SectorView>,
    pub series: Vec<MinutePoint>,
    pub updated_at: i64,
    pub window_minutes: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectorDetailDto {
    pub sector: SectorView,
    pub series: Vec<MinutePoint>,
    pub members: Vec<StockRow>,
    pub member_total: i64,
    pub stats: SectorDetailStats,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SectorDetailStats {
    pub limit_up: i64,
    pub big_gain: i64,
    pub up: i64,
    pub down: i64,
    pub amount: f64,
    pub top3_amount_ratio: f64,
    pub avg_pct: f64,
    pub median_pct: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDayDto {
    pub day: String,
    pub market_series: Vec<MarketMinute>,
    pub events: Vec<Event>,
    pub top_sectors: Vec<SectorView>,
    pub limit_up_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MarketMinute {
    pub minute: String,
    pub up: i64,
    pub down: i64,
    pub flat: i64,
    pub limit_up: i64,
    pub limit_down: i64,
    pub broken: i64,
    pub high5: i64,
    pub high8: i64,
    pub amount: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDayInfo {
    pub day: String,
    pub note: String,
    pub rows: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapDto {
    pub app_version: String,
    pub settings: crate::config::AppConfig,
    pub naming: crate::config::NamingConfig,
    pub session: SessionInfo,
    pub health: Vec<HealthDto>,
    pub watchlist: Vec<serde_json::Value>,
    pub layout: Option<String>,
    pub data_dir: String,
    pub calendar: Vec<String>,
    pub calendar_verified: bool,
    pub started_at: i64,
    pub degraded: bool,
}

