//! 东方财富数据源适配层。
//!
//! 所有接口均经过实测确认（详见 `docs/数据接口说明.md`），字段映射集中在
//! [`crate::normalize`]，本文件只负责「请求 → 原始结构体」。
//!
//! 设计约束：
//! - 单主机最大并发由采集层配合 [`crate::infra::Gate`] 限流；
//! - 每类请求有独立最小间隔，重试 3 次、指数退避 + 抖动；
//! - 连续 5 次失败进入 60s 熔断，期间直接返回错误，由上层保留陈旧快照。

use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use reqwest::header::{HeaderMap, HeaderValue, REFERER};
use serde_json::Value;

use crate::config::AppConfig;
use crate::domain::{IndexQuote, PoolStock, SectorKind, SectorQuote, StockQuote};
use crate::error::{AppError, AppResult};
use crate::infra::{backoff_duration, now_ms, Gate, Health, Throttle};
use crate::normalize::{int, is_st_name, limit_price, limit_ratio, num, round_half_up, seal_state, text};

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

const INDEX_SECIDS: &[(&str, &str)] = &[
    ("1.000001", "上证指数"),
    ("0.399001", "深证成指"),
    ("0.399006", "创业板指"),
    ("1.000688", "科创50"),
    ("0.899050", "北证50"),
];

pub struct Eastmoney {
    http: reqwest::Client,
    health: Arc<Health>,
    throttle: Arc<Throttle>,
    gate: Gate,
    cfg: Arc<RwLock<AppConfig>>,
}

/// 涨停 / 炸板 / 跌停池一次抓取结果。
#[derive(Default, Clone, Debug)]
pub struct Pools {
    pub sealed: Vec<PoolStock>,
    pub broken: Vec<PoolStock>,
    pub limit_down: Vec<PoolStock>,
    pub sealed_total: i32,
    pub broken_total: i32,
    pub limit_down_total: i32,
}

/// 板块成分股精简结构。
#[derive(Clone, Debug)]
pub struct MemberLite {
    pub code: String,
    pub name: String,
    pub pct: f64,
    pub price: f64,
    pub amount: f64,
}

impl Eastmoney {
    pub fn new(cfg: Arc<RwLock<AppConfig>>, health: Arc<Health>, throttle: Arc<Throttle>, gate: Gate) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(UA)
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .pool_max_idle_per_host(4)
            .gzip(true)
            .build()
            .expect("构建 HTTP 客户端失败");
        Eastmoney { http, health, throttle, gate, cfg }
    }

    fn hosts(&self) -> (String, String, String) {
        let cfg = self.cfg.read();
        (
            cfg.datasource.push2_host.clone(),
            cfg.datasource.push2ex_host.clone(),
            cfg.datasource.push2his_host.clone(),
        )
    }

    fn min_interval(&self, class: &str) -> u64 {
        let cfg = self.cfg.read();
        match class {
            "sector" => cfg.network.sector_interval_ms,
            "sector_boot" => 150,
            "stock" => 400,
            "stock_boot" => 120,
            "pool" => cfg.network.pool_interval_ms,
            "index" => cfg.network.index_interval_ms,
            "calendar" => 60_000,
            "member" => 800,
            _ => 1000,
        }
    }

    async fn get(&self, class: &'static str, url: &str, need_referer: bool) -> AppResult<Value> {
        let mut last_err = String::new();
        // 节流针对一次逻辑请求，不针对重试：否则 60s 类（日历）一次失败会等待一分钟。
        self.throttle.acquire(class, self.min_interval(class)).await;
        for attempt in 0..3u32 {
            if !self.health.can_request(class) {
                return Err(AppError::other("请求熔断中，保留最近有效快照"));
            }
            let _permit = self.gate.acquire().await.map_err(|e| AppError::other(e.to_string()))?;
            self.health.begin(class);
            let start = Instant::now();
            let mut req = self.http.get(url);
            if need_referer {
                let mut h = HeaderMap::new();
                h.insert(REFERER, HeaderValue::from_static("https://quote.eastmoney.com/"));
                req = req.headers(h);
            }
            match req.send().await {
                Ok(resp) => {
                    if !resp.status().is_success() {
                        last_err = format!("HTTP {}", resp.status());
                    } else {
                        match resp.json::<Value>().await {
                            Ok(v) => {
                                self.health.success(class, start.elapsed());
                                return Ok(v);
                            }
                            Err(e) => last_err = format!("解析失败: {e}"),
                        }
                    }
                }
                Err(e) => last_err = format!("网络失败: {e}"),
            }
            self.health.failure(class, &last_err);
            if attempt < 2 {
                tokio::time::sleep(backoff_duration(attempt)).await;
            }
        }
        Err(AppError::other(last_err))
    }

    /// 板块列表单页（pz=100，实测上限），返回 (数据, 总数)。
    pub async fn sector_page(&self, kind: SectorKind, pn: i32) -> AppResult<(Vec<SectorQuote>, i32)> {
        self.sector_page_inner(kind, pn, "sector").await
    }

    /// 启动引导专用：分页连续抓取，类级节流放宽到 150ms；完成首轮后恢复正常节奏。
    pub async fn sector_page_boot(&self, kind: SectorKind, pn: i32) -> AppResult<(Vec<SectorQuote>, i32)> {
        self.sector_page_inner(kind, pn, "sector_boot").await
    }

    async fn sector_page_inner(
        &self,
        kind: SectorKind,
        pn: i32,
        class: &'static str,
    ) -> AppResult<(Vec<SectorQuote>, i32)> {
        let (push2, _, _) = self.hosts();
        let url = format!(
            "https://{push2}/api/qt/clist/get?pn={pn}&pz=100&po=0&np=1&fltt=2&invt=2&fid=f12&fs={fs}&fields=f12,f14,f2,f3,f6,f62,f104,f105,f106,f128,f136,f140",
            fs = kind.fs()
        );
        let v = self.get(class, &url, false).await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let total = int(&data, "total").unwrap_or(0) as i32;
        let mut out = Vec::new();
        if let Some(diff) = data.get("diff").and_then(|d| d.as_array()) {
            for item in diff {
                let code = text(item, "f12");
                if code.is_empty() {
                    continue;
                }
                out.push(SectorQuote {
                    name: text(item, "f14"),
                    kind,
                    pct: num(item, "f3").unwrap_or(0.0),
                    amount: num(item, "f6").unwrap_or(0.0),
                    up: int(item, "f104").unwrap_or(0),
                    down: int(item, "f105").unwrap_or(0),
                    flat: int(item, "f106").unwrap_or(0),
                    lead_name: text(item, "f128"),
                    lead_code: text(item, "f140"),
                    lead_pct: num(item, "f136").unwrap_or(0.0),
                    main_inflow: num(item, "f62"),
                    price: num(item, "f2").unwrap_or(0.0),
                    code,
                    fetched_at: crate::infra::now_ms(),
                });
            }
        }
        Ok((out, total))
    }

    /// 全市场 A 股快照单页（沪深京，含 ST）。返回 (数据, 总数)。
    pub async fn stock_page(&self, pn: i32) -> AppResult<(Vec<StockQuote>, i32)> {
        self.stock_page_inner(pn, "stock").await
    }

    /// 启动引导专用：连续分页，类级节流放宽到 120ms。
    pub async fn stock_page_boot(&self, pn: i32) -> AppResult<(Vec<StockQuote>, i32)> {
        self.stock_page_inner(pn, "stock_boot").await
    }

    async fn stock_page_inner(&self, pn: i32, class: &'static str) -> AppResult<(Vec<StockQuote>, i32)> {
        let (push2, _, _) = self.hosts();
        // m:0+t:6 深主板 / m:0+t:80 创业板 / m:1+t:2 沪主板 / m:1+t:23 科创板 / m:0+t:81+s:2048 北交所
        let url = format!(
            "https://{push2}/api/qt/clist/get?pn={pn}&pz=100&po=0&np=1&fltt=2&invt=2&fid=f12&fs=m:0+t:6,m:0+t:80,m:1+t:2,m:1+t:23,m:0+t:81+s:2048&fields=f12,f14,f13,f2,f3,f6,f15,f18,f17,f100"
        );
        let v = self.get(class, &url, false).await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let total = int(&data, "total").unwrap_or(0) as i32;
        let mut out = Vec::new();
        if let Some(diff) = data.get("diff").and_then(|d| d.as_array()) {
            let now = now_ms();
            for item in diff {
                let code = text(item, "f12");
                let name = text(item, "f14");
                if code.is_empty() || name.is_empty() {
                    continue;
                }
                let price = num(item, "f2").unwrap_or(0.0);
                let prev_close = num(item, "f18").unwrap_or(0.0);
                let high = num(item, "f15").unwrap_or(0.0);
                // 停牌 / 无效行情：价格或昨收缺失时跳过，避免污染统计
                if price <= 0.0 || prev_close <= 0.0 {
                    continue;
                }
                let ratio = limit_ratio(&code, &name);
                let limit = limit_price(prev_close, ratio);
                let (is_sealed, has_touched) = seal_state(price, high, limit);
                out.push(StockQuote {
                    code,
                    name: name.clone(),
                    market: int(item, "f13").unwrap_or(0) as i32,
                    price,
                    pct: num(item, "f3").unwrap_or(0.0),
                    amount: num(item, "f6").unwrap_or(0.0),
                    high,
                    prev_close,
                    open: num(item, "f17").unwrap_or(0.0),
                    industry: text(item, "f100"),
                    limit_ratio: ratio,
                    limit_price: limit,
                    is_st: is_st_name(&name),
                    is_sealed,
                    has_touched,
                    first_seal_at: None,
                    last_seen: now,
                    source: "eastmoney:clist".into(),
                });
            }
        }
        Ok((out, total))
    }

    /// 涨停 / 炸板 / 跌停池（一次交易日）。
    pub async fn pools(&self, day: &str, trade_date: &str) -> AppResult<Pools> {
        let (_, push2ex, _) = self.hosts();
        let ut = "7eea3edcaed734bea9cbfc24409ed989";
        let mut out = Pools::default();

        let zt = format!(
            "https://{push2ex}/getTopicZTPool?ut={ut}&dpt=wz.ztzt&Pageindex=0&pagesize=600&sort=fbt%3Aasc&date={day}"
        );
        match self.get("pool", &zt, true).await {
            Ok(v) => {
                let data = v.get("data").cloned().unwrap_or(Value::Null);
                out.sealed_total = int(&data, "tc").unwrap_or(0) as i32;
                out.sealed = parse_pool(&data, "zt");
            }
            Err(e) => tracing::warn!("涨停池抓取失败: {e}"),
        }

        let zb = format!(
            "https://{push2ex}/getTopicZBPool?ut={ut}&dpt=wz.ztzt&Pageindex=0&pagesize=600&sort=fbt%3Aasc&date={day}"
        );
        match self.get("pool", &zb, true).await {
            Ok(v) => {
                let data = v.get("data").cloned().unwrap_or(Value::Null);
                out.broken_total = int(&data, "tc").unwrap_or(0) as i32;
                out.broken = parse_pool(&data, "zb");
            }
            Err(e) => tracing::warn!("炸板池抓取失败: {e}"),
        }

        let dt = format!(
            "https://{push2ex}/getTopicDTPool?ut={ut}&dpt=wz.ztzt&Pageindex=0&pagesize=600&sort=fbt%3Aasc&date={day}"
        );
        match self.get("pool", &dt, true).await {
            Ok(v) => {
                let data = v.get("data").cloned().unwrap_or(Value::Null);
                out.limit_down_total = int(&data, "tc").unwrap_or(0) as i32;
                out.limit_down = parse_pool(&data, "dt");
            }
            Err(e) => tracing::warn!("跌停池抓取失败: {e}"),
        }

        let _ = trade_date;
        Ok(out)
    }

    pub async fn indexes(&self) -> AppResult<Vec<IndexQuote>> {
        let (push2, _, _) = self.hosts();
        let secids = INDEX_SECIDS.iter().map(|(s, _)| *s).collect::<Vec<_>>().join(",");
        let url = format!("https://{push2}/api/qt/ulist.np/get?fltt=2&invt=2&secids={secids}&fields=f2,f3,f4,f6,f12,f14");
        let v = self.get("index", &url, false).await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let mut out = Vec::new();
        if let Some(diff) = data.get("diff").and_then(|d| d.as_array()) {
            // 接口按请求顺序返回，但可能缺项；用名称补全
            for (secid, name) in INDEX_SECIDS {
                let code = secid.split('.').nth(1).unwrap_or("");
                let hit = diff.iter().find(|d| text(d, "f12") == code);
                let item = match hit {
                    Some(i) => i,
                    None => continue,
                };
                out.push(IndexQuote {
                    code: code.to_string(),
                    name: name.to_string(),
                    price: num(item, "f2").unwrap_or(0.0),
                    pct: num(item, "f3").unwrap_or(0.0),
                    change: num(item, "f4").unwrap_or(0.0),
                    amount: num(item, "f6").unwrap_or(0.0),
                });
            }
        }
        Ok(out)
    }

    /// 交易日历：以上证指数日 K 日期推导，缓存一年。
    pub async fn calendar(&self) -> AppResult<Vec<String>> {
        let (_, _, push2his) = self.hosts();
        let url = format!("https://{push2his}/api/qt/stock/kline/get?secid=1.000001&klt=101&fqt=1&lmt=320&end=20500101&fields1=f1,f2,f3,f4,f5,f6&fields2=f51,f53");
        let v = self.get("calendar", &url, false).await?;
        let klines = v
            .get("data")
            .and_then(|d| d.get("klines"))
            .and_then(|k| k.as_array())
            .cloned()
            .unwrap_or_default();
        let mut days = Vec::new();
        for line in klines {
            if let Some(s) = line.as_str() {
                if let Some(date) = s.split(',').next() {
                    days.push(date.to_string());
                }
            }
        }
        if days.is_empty() {
            return Err(AppError::other("交易日历为空"));
        }
        Ok(days)
    }

    /// 板块成分股单页（概念/行业成分，用于涨停与大涨归属统计）。
    pub async fn sector_members(&self, sector_code: &str, pn: i32) -> AppResult<(Vec<MemberLite>, i32)> {
        let (push2, _, _) = self.hosts();
        let url = format!(
            "https://{push2}/api/qt/clist/get?pn={pn}&pz=100&po=0&np=1&fltt=2&invt=2&fid=f12&fs=b:{sector_code}&fields=f12,f14,f2,f3,f6,f15,f18,f100"
        );
        let v = self.get("member", &url, false).await?;
        let data = v.get("data").cloned().unwrap_or(Value::Null);
        let total = int(&data, "total").unwrap_or(0) as i32;
        let mut out = Vec::new();
        if let Some(diff) = data.get("diff").and_then(|d| d.as_array()) {
            for item in diff {
                let code = text(item, "f12");
                if code.is_empty() {
                    continue;
                }
                out.push(MemberLite {
                    code,
                    name: text(item, "f14"),
                    pct: num(item, "f3").unwrap_or(0.0),
                    price: num(item, "f2").unwrap_or(0.0),
                    amount: num(item, "f6").unwrap_or(0.0),
                });
            }
        }
        Ok((out, total))
    }
}

fn parse_pool(data: &Value, kind: &str) -> Vec<PoolStock> {
    let mut out = Vec::new();
    let Some(arr) = data.get("pool").and_then(|d| d.as_array()) else {
        return out;
    };
    for item in arr {
        let code = text(item, "c");
        if code.is_empty() {
            continue;
        }
        let price = round_half_up(num(item, "p").unwrap_or(0.0) / 1000.0, 2);
        let limit = if kind == "zb" {
            num(item, "ztp").map(|z| round_half_up(z / 1000.0, 2)).unwrap_or(price)
        } else {
            price
        };
        let zttj = item.get("zttj").cloned().unwrap_or(Value::Null);
        let stat = match (int(&zttj, "days"), int(&zttj, "ct")) {
            (Some(d), Some(c)) if d > 0 => format!("{d}天{c}板"),
            _ => String::new(),
        };
        out.push(PoolStock {
            code,
            name: text(item, "n"),
            market: num(item, "m").unwrap_or(0.0) as i32,
            price,
            pct: num(item, "zdp").unwrap_or(0.0),
            amount: num(item, "amount").unwrap_or(0.0),
            limit_price: limit,
            first_time: num(item, "fbt").unwrap_or(0.0) as i32,
            last_time: num(item, "lbt").unwrap_or(0.0) as i32,
            open_count: num(item, "zbc").unwrap_or(0.0) as i32,
            seal_fund: num(item, "fund"),
            turnover_rate: num(item, "hs"),
            float_cap: num(item, "ltsz"),
            consecutive: num(item, "lbc").unwrap_or(0.0) as i32,
            stat,
            industry: text(item, "hybk"),
            status: match kind {
                "zt" => "sealed",
                "zb" => "broken",
                _ => "limit_down",
            }
            .to_string(),
        });
    }
    out
}
