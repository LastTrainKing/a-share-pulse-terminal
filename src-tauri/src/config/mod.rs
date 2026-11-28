//! 配置层：`app_config.json` 的加载、保存、校验与热更新。
//!
//! 所有设置持久化到系统 app data 目录；权重必须满足归一化约束，
//! 否则拒绝保存并向界面返回可读错误。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppConfig {
    pub version: u32,
    pub ui: UiConfig,
    pub network: NetworkConfig,
    pub metrics: MetricsConfig,
    pub storage: StorageConfig,
    pub automation: AutomationConfig,
    pub naming: NamingConfig,
    pub datasource: DatasourceConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            version: 1,
            ui: UiConfig::default(),
            network: NetworkConfig::default(),
            metrics: MetricsConfig::default(),
            storage: StorageConfig::default(),
            automation: AutomationConfig::default(),
            naming: NamingConfig::default(),
            datasource: DatasourceConfig::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiConfig {
    pub theme: String,
    /// 全局 UI 刷新间隔（毫秒），最低 6s，避免频繁重绘
    pub refresh_ms: u64,
    pub page_size: usize,
    pub show_treemap: bool,
    pub show_bump: bool,
    pub reduce_motion: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        UiConfig {
            theme: "dark".into(),
            refresh_ms: 6000,
            page_size: 10,
            show_treemap: true,
            show_bump: true,
            reduce_motion: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NetStrategy {
    Turbo,
    Standard,
    Eco,
}

impl NetStrategy {
    pub fn as_str(&self) -> &'static str {
        match self {
            NetStrategy::Turbo => "turbo",
            NetStrategy::Standard => "standard",
            NetStrategy::Eco => "eco",
        }
    }
    pub fn parse(s: &str) -> NetStrategy {
        match s {
            "turbo" => NetStrategy::Turbo,
            "eco" => NetStrategy::Eco,
            _ => NetStrategy::Standard,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NetworkConfig {
    pub strategy: NetStrategy,
    /// 板块列表刷新间隔（最小 6000ms）
    pub sector_interval_ms: u64,
    /// 涨停/炸板池刷新间隔（最小 6000ms）
    pub pool_interval_ms: u64,
    /// 指数刷新间隔（最小 6000ms）
    pub index_interval_ms: u64,
    /// 每个采集 tick 扫描的全市场分页数（1~6）
    pub sweep_pages_per_tick: usize,
    /// 板块资金流刷新间隔（最小 15000ms）
    pub flow_interval_ms: u64,
    /// 单主机最大并发（1~4）
    pub max_concurrency: usize,
    /// 概念成分股爬取节流（每批概念数 1~4）
    pub concept_batch: usize,
    /// 概念成分股爬取节奏（毫秒）
    pub concept_interval_ms: u64,
    /// 是否允许在非交易时段自动采集（false=仅启动时拉一次收盘快照）
    pub poll_when_closed: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig {
            strategy: NetStrategy::Standard,
            sector_interval_ms: 6000,
            pool_interval_ms: 6000,
            index_interval_ms: 6000,
            sweep_pages_per_tick: 2,
            flow_interval_ms: 15000,
            max_concurrency: 4,
            concept_batch: 2,
            concept_interval_ms: 30000,
            poll_when_closed: false,
        }
    }
}

impl NetworkConfig {
    /// 按策略预设套用间隔；收紧到协议允许的最小值（只能放宽，不能更激进）。
    pub fn apply_strategy(&mut self, s: &NetStrategy) {
        self.strategy = s.clone();
        match s {
            NetStrategy::Turbo => {
                self.sector_interval_ms = 6000;
                self.pool_interval_ms = 6000;
                self.index_interval_ms = 6000;
                self.sweep_pages_per_tick = 3;
                self.flow_interval_ms = 15000;
                self.concept_interval_ms = 20000;
            }
            NetStrategy::Standard => {
                self.sector_interval_ms = 6000;
                self.pool_interval_ms = 6000;
                self.index_interval_ms = 6000;
                self.sweep_pages_per_tick = 2;
                self.flow_interval_ms = 30000;
                self.concept_interval_ms = 30000;
            }
            NetStrategy::Eco => {
                self.sector_interval_ms = 20000;
                self.pool_interval_ms = 20000;
                self.index_interval_ms = 60000;
                self.sweep_pages_per_tick = 1;
                self.flow_interval_ms = 90000;
                self.concept_interval_ms = 90000;
            }
        }
    }

    /// 强制协议下限（任何策略/自定义值均不得低于此）。
    pub fn clamp(&mut self) {
        self.sector_interval_ms = self.sector_interval_ms.max(6000).min(600_000);
        self.pool_interval_ms = self.pool_interval_ms.max(6000).min(600_000);
        self.index_interval_ms = self.index_interval_ms.max(6000).min(600_000);
        self.flow_interval_ms = self.flow_interval_ms.max(15000).min(600_000);
        self.sweep_pages_per_tick = self.sweep_pages_per_tick.clamp(1, 6);
        self.max_concurrency = self.max_concurrency.clamp(1, 4);
        self.concept_batch = self.concept_batch.clamp(1, 4);
        self.concept_interval_ms = self.concept_interval_ms.clamp(10_000, 3_600_000);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HeatWeights {
    pub limit_up: f64,
    pub big_gain: f64,
    pub amount: f64,
    pub amount_change: f64,
    pub up_ratio: f64,
    pub lead: f64,
}

impl Default for HeatWeights {
    fn default() -> Self {
        HeatWeights {
            limit_up: 0.25,
            big_gain: 0.20,
            amount: 0.20,
            amount_change: 0.15,
            up_ratio: 0.10,
            lead: 0.10,
        }
    }
}

impl HeatWeights {
    pub fn sum(&self) -> f64 {
        self.limit_up + self.big_gain + self.amount + self.amount_change + self.up_ratio + self.lead
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PctWeights {
    pub pct: f64,
    pub up_ratio: f64,
    pub median: f64,
}

impl Default for PctWeights {
    fn default() -> Self {
        PctWeights {
            pct: 0.50,
            up_ratio: 0.30,
            median: 0.20,
        }
    }
}

impl PctWeights {
    pub fn sum(&self) -> f64 {
        self.pct + self.up_ratio + self.median
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ScoreWeights {
    pub p: f64,
    pub h: f64,
}

impl Default for ScoreWeights {
    fn default() -> Self {
        ScoreWeights { p: 0.60, h: 0.40 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SurgeWeights {
    pub amount_delta: f64,
    pub pct_delta: f64,
    pub up_delta: f64,
    pub limit_delta: f64,
    pub lead: f64,
}

impl Default for SurgeWeights {
    fn default() -> Self {
        SurgeWeights {
            amount_delta: 0.35,
            pct_delta: 0.25,
            up_delta: 0.20,
            limit_delta: 0.10,
            lead: 0.10,
        }
    }
}

impl SurgeWeights {
    pub fn sum(&self) -> f64 {
        self.amount_delta + self.pct_delta + self.up_delta + self.limit_delta + self.lead
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PersistenceThresholds {
    pub strong_score: f64,
    pub strong_std: f64,
    pub rising_score: f64,
    pub pulse_score: f64,
    pub pulse_surge: f64,
    pub fade_score: f64,
}

impl Default for PersistenceThresholds {
    fn default() -> Self {
        PersistenceThresholds {
            strong_score: 70.0,
            strong_std: 2.0,
            rising_score: 60.0,
            pulse_score: 50.0,
            pulse_surge: 80.0,
            fade_score: 55.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MetricsConfig {
    pub heat: HeatWeights,
    pub pct: PctWeights,
    pub score: ScoreWeights,
    pub surge: SurgeWeights,
    pub persistence: PersistenceThresholds,
    /// 大涨阈值（%），默认 8.0
    pub big_gain_threshold: f64,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        MetricsConfig {
            heat: HeatWeights::default(),
            pct: PctWeights::default(),
            score: ScoreWeights::default(),
            surge: SurgeWeights::default(),
            persistence: PersistenceThresholds::default(),
            big_gain_threshold: 8.0,
        }
    }
}

impl MetricsConfig {
    /// 校验：所有权重为正且各自归一化，阈值合法。
    pub fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let checks = [
            ("热度权重", self.heat.sum()),
            ("涨幅分权重", self.pct.sum()),
            ("综合分权重", self.score.p + self.score.h),
            ("异动分权重", self.surge.sum()),
        ];
        for (name, sum) in checks {
            if (sum - 1.0).abs() > 1e-3 {
                errs.push(format!("{name}之和必须为 1，当前为 {sum:.3}"));
            }
        }
        for (name, v) in [
            ("涨停权重", self.heat.limit_up),
            ("大涨权重", self.heat.big_gain),
            ("成交额权重", self.heat.amount),
            ("成交额变化权重", self.heat.amount_change),
            ("上涨占比权重", self.heat.up_ratio),
            ("领涨权重", self.heat.lead),
            ("涨幅分-涨跌幅权重", self.pct.pct),
            ("涨幅分-上涨占比权重", self.pct.up_ratio),
            ("涨幅分-中位数权重", self.pct.median),
            ("综合分-P 权重", self.score.p),
            ("综合分-H 权重", self.score.h),
        ] {
            if v < 0.0 {
                errs.push(format!("{name}不能为负"));
            }
        }
        if !(1.0..=20.0).contains(&self.big_gain_threshold) {
            errs.push("大涨阈值需在 1%~20% 之间".to_string());
        }
        errs
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StorageConfig {
    /// 按交易日保留天数（默认 30）
    pub retention_days: u32,
    /// 自定义数据库文件路径（空=默认 app data）
    pub db_path: Option<String>,
    /// 每日清理时刻（24 小时制，默认 15:35）
    pub cleanup_hour: u32,
    pub cleanup_minute: u32,
}

impl Default for StorageConfig {
    fn default() -> Self {
        StorageConfig {
            retention_days: 30,
            db_path: None,
            cleanup_hour: 15,
            cleanup_minute: 35,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AutomationConfig {
    pub autostart: bool,
    pub tray: bool,
    pub start_minimized: bool,
}

impl Default for AutomationConfig {
    fn default() -> Self {
        AutomationConfig {
            autostart: false,
            tray: true,
            start_minimized: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NamingConfig {
    pub app_title: String,
    pub tagline: String,
    pub cockpit: String,
    pub sectors: String,
    pub limit_up: String,
    pub big_gain: String,
    pub surge_5m: String,
    pub history: String,
    pub settings: String,
}

impl Default for NamingConfig {
    fn default() -> Self {
        NamingConfig {
            app_title: "A股热点脉冲".into(),
            tagline: "实时热点轮动监控终端".into(),
            cockpit: "市场全景驾驶舱".into(),
            sectors: "板块热度".into(),
            limit_up: "涨停专题".into(),
            big_gain: "大涨专题".into(),
            surge_5m: "5分钟异动".into(),
            history: "历史回放".into(),
            settings: "设置中心".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DatasourceConfig {
    /// push2 主机（可替换为备用域名）
    pub push2_host: String,
    pub push2ex_host: String,
    pub push2his_host: String,
    /// 是否启用备用数据源降级（当前实现：主源失败→熔断→陈旧快照）
    pub enable_fallback: bool,
}

impl Default for DatasourceConfig {
    fn default() -> Self {
        DatasourceConfig {
            push2_host: "push2.eastmoney.com".into(),
            push2ex_host: "push2ex.eastmoney.com".into(),
            push2his_host: "push2his.eastmoney.com".into(),
            enable_fallback: true,
        }
    }
}

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join("app_config.json")
}

impl AppConfig {
    /// 读取配置；文件缺失或损坏时返回默认配置并写回。
    pub fn load(dir: &Path) -> AppConfig {
        let path = config_path(dir);
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<AppConfig>(&text) {
                Ok(mut cfg) => {
                    cfg.normalize();
                    cfg
                }
                Err(err) => {
                    tracing::warn!("配置文件解析失败，使用默认配置: {err}");
                    let cfg = AppConfig::default();
                    let _ = cfg.save(dir);
                    cfg
                }
            },
            Err(_) => {
                let cfg = AppConfig::default();
                let _ = cfg.save(dir);
                cfg
            }
        }
    }

    pub fn save(&self, dir: &Path) -> AppResult<()> {
        std::fs::create_dir_all(dir)?;
        let path = config_path(dir);
        let tmp = path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn normalize(&mut self) {
        self.network.clamp();
        self.ui.refresh_ms = self.ui.refresh_ms.clamp(6000, 300_000);
        self.ui.page_size = self.ui.page_size.clamp(5, 50);
        self.storage.retention_days = self.storage.retention_days.clamp(1, 365);
        self.storage.cleanup_hour = self.storage.cleanup_hour.min(23);
        self.storage.cleanup_minute = self.storage.cleanup_minute.min(59);
        if self.metrics.big_gain_threshold < 1.0 || self.metrics.big_gain_threshold > 20.0 {
            self.metrics.big_gain_threshold = 8.0;
        }
    }

    /// 保存前校验，返回人类可读错误。
    pub fn validate(&self) -> AppResult<()> {
        let mut errs = self.metrics.validate();
        if !errs.is_empty() {
            return Err(AppError::other(errs.join("；")));
        }
        if self.storage.retention_days < 1 || self.storage.retention_days > 365 {
            errs.push("历史保留天数需在 1~365 之间".into());
        }
        if !errs.is_empty() {
            return Err(AppError::other(errs.join("；")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_weights_are_normalized() {
        let cfg = AppConfig::default();
        assert!(cfg.metrics.validate().is_empty());
    }

    #[test]
    fn invalid_weights_rejected() {
        let mut cfg = AppConfig::default();
        cfg.metrics.heat.limit_up = 0.5;
        assert!(!cfg.metrics.validate().is_empty());
    }

    #[test]
    fn ui_refresh_floor_is_six_seconds() {
        let mut cfg = AppConfig::default();
        cfg.ui.refresh_ms = 1000;
        cfg.normalize();
        assert_eq!(cfg.ui.refresh_ms, 6000);
        assert_eq!(AppConfig::default().ui.refresh_ms, 6000);
    }

    #[test]
    fn strategy_clamped_to_protocol_minimum() {
        let mut net = NetworkConfig::default();
        net.apply_strategy(&NetStrategy::Turbo);
        net.sector_interval_ms = 1000; // 伪造更激进值
        net.clamp();
        assert_eq!(net.sector_interval_ms, 6000);
        assert_eq!(net.pool_interval_ms, 6000);
        assert_eq!(net.index_interval_ms, 6000);
    }
}
