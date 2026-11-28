//! 由原始行情推导指标、板块视图与市场统计。

use std::collections::{HashMap, HashSet};

use crate::config::AppConfig;
use crate::domain::views::SectorView;
use crate::domain::{DataStatus, MarketStats, Meta, MinutePoint, SectorKind, SectorQuote, StockQuote};
use crate::metrics::{counts, heat, median, persistence, surge, SectorMetric};
use crate::normalize::{limit_down_price, normalize_sector_name};

use super::{compact_day, MarketCache};

const SECTOR_VIEW_PREFIX: [SectorKind; 3] = [SectorKind::Industry, SectorKind::Concept, SectorKind::Region];

pub fn recompute(cache: &mut MarketCache, cfg: &AppConfig, now: i64, closed: bool, degraded: bool) {
    let threshold = cfg.metrics.big_gain_threshold;

    let sealed_codes: HashSet<String> = if cache.pools.ok_sealed && !cache.pools.sealed.is_empty() {
        cache.pools.sealed.iter().map(|p| p.code.clone()).collect()
    } else {
        cache
            .stocks
            .values()
            .filter(|s| s.is_sealed)
            .map(|s| s.code.clone())
            .collect()
    };
    let mut big_codes = counts::big_gain_codes(&cache.stocks, threshold);
    for p in cache.pools.sealed.iter().chain(cache.pools.broken.iter()) {
        if p.pct >= threshold {
            big_codes.insert(p.code.clone());
        }
    }

    let mut industry_counts: HashMap<String, i64> = HashMap::new();
    for p in &cache.pools.sealed {
        let key = normalize_sector_name(&p.industry);
        if !key.is_empty() {
            *industry_counts.entry(key).or_insert(0) += 1;
        }
    }

    // 行业成分股按行业名称聚合，供中位数与涨停/大涨统计
    let industry_medians = industry_median_map(&cache.stocks);

    for kind in SECTOR_VIEW_PREFIX {
        let quotes: Vec<SectorQuote> = cache.quotes(kind).values().cloned().collect();
        if quotes.is_empty() {
            continue;
        }
        let limit_map = if kind == SectorKind::Industry {
            industry_counts.clone()
        } else {
            HashMap::new()
        };
        let count_res = counts::compute(&counts::CountInputs {
            kind,
            quotes: &quotes,
            stocks: &cache.stocks,
            sealed_codes: &sealed_codes,
            big_codes: &big_codes,
            pool_by_industry: &limit_map,
            concept_members: &cache.concept_map,
            concept_ready: &cache.concept_ready,
        });

        let medians = match kind {
            SectorKind::Industry => quotes
                .iter()
                .filter_map(|q| industry_medians.get(&q.name).map(|m| (q.code.clone(), *m)))
                .collect(),
            SectorKind::Concept => concept_median_map(&quotes, &cache.concept_map, &cache.stocks),
            SectorKind::Region => HashMap::new(),
        };

        let target = minute_minus(now, 5);
        let amount_5m: HashMap<String, f64> = quotes
            .iter()
            .filter_map(|q| {
                at_or_before(cache.minute_hist.get(&q.code)?, &target).map(|p| (q.code.clone(), p.amount))
            })
            .collect();
        let baselines: HashMap<String, surge::Baseline> = quotes
            .iter()
            .filter_map(|q| {
                let p = at_or_before(cache.minute_hist.get(&q.code)?, &target)?;
                Some((
                    q.code.clone(),
                    surge::Baseline {
                        amount: p.amount,
                        pct: p.pct,
                        up_ratio: if p.up + p.down > 0 { p.up as f64 / (p.up + p.down) as f64 } else { 0.5 },
                        limit_up: p.limit_up,
                        lead_pct: q.lead_pct,
                    },
                ))
            })
            .collect();

        let mut metrics = heat::compute(heat::HeatInput {
            quotes: &quotes,
            limit_up: &count_res.limit_up,
            big_gain: &count_res.big_gain,
            amount_5m_ago: &amount_5m,
            median_pct: &medians,
            coverage: &count_res.coverage,
            cfg: &cfg.metrics,
        });

        let surge_out = if closed {
            // 收盘 / 午休 / 盘前没有真实的 5 分钟滚动窗口，禁止用静态基线算出伪异动
            Vec::new()
        } else {
            surge::compute(&quotes, &count_res.limit_up, &baselines, &cfg.metrics.surge)
        };
        let mut surges = HashMap::new();
        let mut deltas = HashMap::new();
        for (code, m, dp, du, dl, da) in surge_out {
            surges.insert(code.clone(), m);
            deltas.insert(code, (dp, du, dl, da));
        }
        surge::apply(&mut metrics, &surges, &deltas);

        let member_counts: HashMap<String, i64> = quotes.iter().map(|q| (q.code.clone(), q.up + q.down)).collect();
        let hist = persistence::PersistenceInput {
            rank_hist: &cache.rank_hist,
            surge_hist: &cache.surge_hist,
            member_counts: &member_counts,
            thresholds: &cfg.metrics.persistence,
        };
        persistence::apply(&mut metrics, &hist);

        for m in metrics.iter_mut() {
            m.delta_5m = persistence::delta_5m(cache.rank_hist.get(&m.code), m.heat_rank);
        }

        // 构建视图
        let mut views: Vec<SectorView> = Vec::with_capacity(quotes.len());
        for q in &quotes {
            let m = match metrics.iter().find(|m| m.code == q.code) {
                Some(m) => m.clone(),
                None => SectorMetric::default(),
            };
            let status = view_status(q.fetched_at, now, closed, degraded, cfg.network.sector_interval_ms);
            let mut view = SectorView {
                code: q.code.clone(),
                name: q.name.clone(),
                kind: kind.as_str().to_string(),
                pct: q.pct,
                price: q.price,
                amount: q.amount,
                up: q.up,
                down: q.down,
                flat: q.flat,
                up_ratio: m.up_ratio,
                lead_name: q.lead_name.clone(),
                lead_code: q.lead_code.clone(),
                lead_pct: q.lead_pct,
                main_inflow: q.main_inflow,
                limit_up: m.limit_up,
                big_gain: m.big_gain,
                coverage: m.coverage.clone(),
                amount_delta_5m: m.amount_delta,
                amount_delta_ratio: m.amount_delta_ratio,
                heat: m.heat,
                heat_rank: m.heat_rank,
                pct_score: m.pct_score,
                pct_rank: m.pct_rank,
                score: m.score,
                score_rank: m.score_rank,
                surge: m.surge,
                surge_rank: m.surge_rank,
                delta_5m: m.delta_5m,
                persistence: m.persistence,
                persistence_class: m.persistence_class.clone(),
                rank_slope: m.rank_slope,
                meta: status,
            };
            view.meta.age_ms = (now - q.fetched_at).max(0);
            views.push(view);
        }
        for m in &metrics {
            cache.metrics.insert(m.code.clone(), m.clone());
        }
        for v in views {
            cache.views.insert(v.code.clone(), v);
        }
    }

    cache.market = market_stats(cache, now, threshold, closed);
    cache.updated_at = now;
    cache.degraded = degraded;
    if degraded {
        cache.degraded_reason = Some("数据源请求异常，界面展示最近有效快照".into());
    } else {
        cache.degraded_reason = None;
    }
}

fn view_status(fetched_at: i64, now: i64, closed: bool, degraded: bool, interval_ms: u64) -> Meta {
    let age = (now - fetched_at).max(0);
    let interval = interval_ms as i64;
    let mut meta = Meta::now("eastmoney:clist");
    meta.fetch_time = fetched_at;
    meta.age_ms = age;
    let status = if closed {
        DataStatus::Closed
    } else if degraded && age > interval * 2 + 3000 {
        DataStatus::Stale
    } else if age > interval * 2 + 2000 {
        DataStatus::Delayed
    } else {
        DataStatus::Live
    };
    meta.with_status(status)
}

fn minute_minus(now: i64, minutes: i64) -> String {
    let dt = chrono::Local::now();
    let _ = now;
    (dt - chrono::Duration::minutes(minutes)).format("%H:%M").to_string()
}

fn at_or_before<'a>(hist: &'a [MinutePoint], target: &str) -> Option<&'a MinutePoint> {
    hist.iter().rev().find(|p| p.minute.as_str() <= target)
}

fn industry_median_map(stocks: &HashMap<String, StockQuote>) -> HashMap<String, f64> {
    let mut groups: HashMap<&str, Vec<f64>> = HashMap::new();
    for s in stocks.values() {
        groups.entry(s.industry.as_str()).or_default().push(s.pct);
    }
    groups
        .into_iter()
        .map(|(k, v)| (k.to_string(), median(&v)))
        .collect()
}

fn concept_median_map(
    quotes: &[SectorQuote],
    members: &HashMap<String, HashSet<String>>,
    stocks: &HashMap<String, StockQuote>,
) -> HashMap<String, f64> {
    let mut out = HashMap::new();
    for q in quotes {
        if let Some(list) = members.get(&q.code) {
            let vals: Vec<f64> = list
                .iter()
                .filter_map(|code| stocks.get(code).map(|s| s.pct))
                .collect();
            if !vals.is_empty() {
                out.insert(q.code.clone(), median(&vals));
            }
        }
    }
    out
}

pub fn market_stats(cache: &MarketCache, now: i64, threshold: f64, closed: bool) -> MarketStats {
    let mut up = 0i64;
    let mut down = 0i64;
    let mut flat = 0i64;
    let mut high5 = 0i64;
    let mut high8 = 0i64;
    let mut amount = 0.0f64;
    let mut scanned = 0i64;
    let mut local_limit_up = 0i64;
    let mut local_limit_down = 0i64;
    let mut local_touched = 0i64;
    let mut local_broken = 0i64;

    let freshness_limit = if closed { i64::MAX } else { 180_000 };
    for s in cache.stocks.values() {
        if now - s.last_seen > freshness_limit {
            continue;
        }
        scanned += 1;
        amount += s.amount;
        if s.pct > 0.0 {
            up += 1;
        } else if s.pct < 0.0 {
            down += 1;
        } else {
            flat += 1;
        }
        if s.pct >= 5.0 {
            high5 += 1;
        }
        if s.pct >= threshold.max(8.0) {
            high8 += 1;
        }
        if s.is_sealed {
            local_limit_up += 1;
        }
        if s.is_sealed || s.has_touched {
            local_touched += 1;
        }
        if s.has_touched && !s.is_sealed {
            local_broken += 1;
        }
        let ld = limit_down_price(s.prev_close, s.limit_ratio);
        if ld > 0.0 && s.price <= ld + 0.0001 {
            local_limit_down += 1;
        }
    }

    let mut touched_codes: HashSet<&str> = HashSet::new();
    for p in cache.pools.sealed.iter().chain(cache.pools.broken.iter()) {
        touched_codes.insert(p.code.as_str());
    }

    let limit_up = if cache.pools.ok_sealed {
        cache.pools.sealed_total as i64
    } else {
        local_limit_up
    };
    let limit_down = if cache.pools.ok_limit_down {
        cache.pools.limit_down_total as i64
    } else {
        local_limit_down
    };
    let broken = if cache.pools.ok_broken {
        cache.pools.broken_total as i64
    } else {
        local_broken
    };
    let touched = if cache.pools.ok_sealed && cache.pools.ok_broken {
        touched_codes.len() as i64
    } else {
        local_touched
    };

    let total = cache.stock_total.max(scanned as i32) as i64;
    MarketStats {
        up,
        down,
        flat,
        limit_up,
        limit_down,
        broken,
        touched,
        high5,
        high8,
        amount,
        scanned,
        total,
        coverage: if total > 0 { scanned as f64 / total as f64 } else { 0.0 },
        scan_age_ms: cache.stock_sweep_age_ms,
    }
}

/// 板块大类里取指定榜单（供驾驶舱）。
pub fn list_of(cache: &MarketCache, kind: SectorKind, by: &str, limit: usize) -> Vec<SectorView> {
    let mut v = cache.views_of(kind);
    match by {
        "pct" => v.sort_by(|a, b| b.pct_score.partial_cmp(&a.pct_score).unwrap_or(std::cmp::Ordering::Equal)),
        "amount" => v.sort_by(|a, b| b.amount_delta_5m.partial_cmp(&a.amount_delta_5m).unwrap_or(std::cmp::Ordering::Equal)),
        "surge" => v.sort_by(|a, b| b.surge.partial_cmp(&a.surge).unwrap_or(std::cmp::Ordering::Equal)),
        _ => v.sort_by(|a, b| b.heat.partial_cmp(&a.heat).unwrap_or(std::cmp::Ordering::Equal)),
    }
    v.truncate(limit);
    v
}

pub fn compact(cache: &MarketCache) -> String {
    compact_day(&cache.day)
}
