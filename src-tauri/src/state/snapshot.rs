//! 视图组装：把缓存快照转换为前端 DTO。

use std::collections::HashMap;

use chrono::TimeZone;

use crate::domain::views::{
    BigGainDto, CockpitDto, GroupRow, RankRow, SectorDetailDto, SectorDetailStats, SectorView, StockRow, SurgeDto,
    TopLists, TopicsDto,
};
use crate::domain::{HealthDto, PoolStock, SectorKind, StockQuote};
use crate::metrics::median;
use crate::normalize::hhmmss;

use super::{session_of, AppState, MarketCache};

pub fn cockpit(state: &AppState) -> CockpitDto {
    let cache = state.cache.read();
    let (industry_heat, concept_heat) = (
        sort_views(&cache, SectorKind::Industry, "heat", 10),
        sort_views(&cache, SectorKind::Concept, "heat", 10),
    );
    let (industry_pct, concept_pct) = (
        sort_views(&cache, SectorKind::Industry, "pct", 10),
        sort_views(&cache, SectorKind::Concept, "pct", 10),
    );
    let mut amount_views: Vec<SectorView> = cache
        .views
        .values()
        .filter(|v| v.kind != "region")
        .cloned()
        .collect();
    amount_views.sort_by(|a, b| b.amount_delta_5m.partial_cmp(&a.amount_delta_5m).unwrap_or(std::cmp::Ordering::Equal));
    amount_views.truncate(10);

    let mut surge_views: Vec<SectorView> = amount_views.clone();
    surge_views = cache
        .views
        .values()
        .filter(|v| v.kind != "region")
        .cloned()
        .collect();
    surge_views.sort_by(|a, b| b.surge.partial_cmp(&a.surge).unwrap_or(std::cmp::Ordering::Equal));
    surge_views.truncate(10);

    let mut persistence: Vec<SectorView> = cache
        .views
        .values()
        .filter(|v| v.kind != "region")
        .cloned()
        .collect();
    persistence.sort_by(|a, b| b.persistence.partial_cmp(&a.persistence).unwrap_or(std::cmp::Ordering::Equal));
    persistence.truncate(12);

    CockpitDto {
        market: cache.market.clone(),
        indexes: cache.indexes.clone(),
        lists: TopLists {
            industry_heat: rows(&industry_heat),
            concept_heat: rows(&concept_heat),
            industry_pct: rows(&industry_pct),
            concept_pct: rows(&concept_pct),
            amount_surge: rows(&amount_views),
            surge_5m: rows(&surge_views),
        },
        persistence,
        bump: cache.bump.iter().cloned().collect(),
        events: cache.events.iter().take(80).cloned().collect(),
        session: session_of(&cache),
        health: state.health.view().iter().map(health_dto).collect(),
        updated_at: cache.updated_at,
        version: state.version.load(std::sync::atomic::Ordering::Relaxed),
        degraded: cache.degraded,
        degraded_reason: cache.degraded_reason.clone(),
    }
}

fn health_dto(v: &crate::infra::HealthView) -> HealthDto {
    HealthDto {
        class: v.class.clone(),
        label: v.label.clone(),
        ok: v.ok,
        consecutive_failures: v.consecutive_failures,
        circuit_open: v.circuit_open,
        last_latency_ms: v.last_latency_ms,
        last_error: v.last_error.clone(),
        last_ok_at: v.last_ok_at,
        requests: v.requests,
        failures: v.failures,
    }
}

fn sort_views(cache: &MarketCache, kind: SectorKind, by: &str, n: usize) -> Vec<SectorView> {
    let mut v = cache.views_of(kind);
    match by {
        "pct" => v.sort_by(|a, b| b.pct_score.partial_cmp(&a.pct_score).unwrap_or(std::cmp::Ordering::Equal)),
        "surge" => v.sort_by(|a, b| b.surge.partial_cmp(&a.surge).unwrap_or(std::cmp::Ordering::Equal)),
        _ => v.sort_by(|a, b| b.heat.partial_cmp(&a.heat).unwrap_or(std::cmp::Ordering::Equal)),
    }
    v.truncate(n);
    v
}

pub fn rows(views: &[SectorView]) -> Vec<RankRow> {
    views
        .iter()
        .enumerate()
        .map(|(i, v)| RankRow {
            rank: i + 1,
            code: v.code.clone(),
            name: v.name.clone(),
            kind: v.kind.clone(),
            pct: v.pct,
            heat: v.heat,
            score: v.score,
            amount: v.amount,
            limit_up: v.limit_up,
            big_gain: v.big_gain,
            lead_name: v.lead_name.clone(),
            delta: v.delta_5m,
            surge: v.surge,
        })
        .collect()
}

pub fn sectors(state: &AppState, kind: SectorKind) -> Vec<SectorView> {
    let cache = state.cache.read();
    let mut v = cache.views_of(kind);
    v.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    v
}

pub fn sector_detail(state: &AppState, code: &str) -> SectorDetailDto {
    let cache = state.cache.read();
    let mut sector = cache.views.get(code).cloned().unwrap_or_default();
    if sector.code.is_empty() {
        sector.code = code.to_string();
        sector.kind = "unknown".into();
    }
    let series = cache.minute_hist.get(code).cloned().unwrap_or_default();
    let mut members: Vec<StockRow> = Vec::new();
    if sector.kind == "industry" {
        for s in cache.stocks.values() {
            if s.industry == sector.name {
                members.push(stock_row(s));
            }
        }
    } else if sector.kind == "concept" {
        if let Some(list) = cache.concept_map.get(code) {
            for c in list {
                if let Some(s) = cache.stocks.get(c) {
                    members.push(stock_row(s));
                }
            }
        }
    }
    members.sort_by(|a, b| b.pct.partial_cmp(&a.pct).unwrap_or(std::cmp::Ordering::Equal));
    let member_total = sector.up + sector.down;
    let pcts: Vec<f64> = members.iter().map(|m| m.pct).collect();
    let amounts: Vec<f64> = members.iter().map(|m| m.amount).collect();
    let total_amount: f64 = amounts.iter().sum();
    let mut sorted_amounts = amounts.clone();
    sorted_amounts.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let top3: f64 = sorted_amounts.iter().take(3).sum();
    let stats = SectorDetailStats {
        limit_up: sector.limit_up,
        big_gain: sector.big_gain,
        up: sector.up,
        down: sector.down,
        amount: sector.amount,
        top3_amount_ratio: if total_amount > 0.0 { top3 / total_amount } else { 0.0 },
        avg_pct: if pcts.is_empty() { sector.pct } else { pcts.iter().sum::<f64>() / pcts.len() as f64 },
        median_pct: if pcts.is_empty() { sector.pct } else { median(&pcts) },
    };
    members.truncate(30);
    SectorDetailDto {
        sector,
        series,
        member_total,
        members,
        stats,
    }
}

fn default_view(code: &str) -> SectorView {
    SectorView {
        code: code.into(),
        name: code.into(),
        kind: "industry".into(),
        pct: 0.0,
        price: 0.0,
        amount: 0.0,
        up: 0,
        down: 0,
        flat: 0,
        up_ratio: 0.0,
        lead_name: String::new(),
        lead_code: String::new(),
        lead_pct: 0.0,
        main_inflow: None,
        limit_up: 0,
        big_gain: 0,
        coverage: "none".into(),
        amount_delta_5m: 0.0,
        amount_delta_ratio: 0.0,
        heat: 0.0,
        heat_rank: 0,
        pct_score: 0.0,
        pct_rank: 0,
        score: 0.0,
        score_rank: 0,
        surge: 0.0,
        surge_rank: 0,
        delta_5m: 0,
        persistence: 0.0,
        persistence_class: "观察型".into(),
        rank_slope: 0.0,
        meta: crate::domain::Meta::now("none"),
    }
}

pub fn stock_row(s: &StockQuote) -> StockRow {
    StockRow {
        code: s.code.clone(),
        name: s.name.clone(),
        price: s.price,
        pct: s.pct,
        amount: s.amount,
        limit_ratio: s.limit_ratio,
        limit_price: s.limit_price,
        is_st: s.is_st,
        industry: s.industry.clone(),
        status: if s.is_sealed {
            "封板".into()
        } else if s.has_touched {
            "触板未封".into()
        } else {
            "大涨".into()
        },
        first_time: s
            .first_seal_at
            .map(|ts| chrono::Local.timestamp_millis_opt(ts).single().map(|d| d.format("%H:%M:%S").to_string()).unwrap_or_default())
            .unwrap_or_default(),
        last_time: String::new(),
        open_count: 0,
        seal_fund: None,
        consecutive: 0,
        stat: String::new(),
        turnover_rate: None,
        float_cap: None,
    }
}

fn pool_row(p: &PoolStock) -> StockRow {
    StockRow {
        code: p.code.clone(),
        name: p.name.clone(),
        price: p.price,
        pct: p.pct,
        amount: p.amount,
        limit_ratio: 0.0,
        limit_price: p.limit_price,
        is_st: p.name.contains("ST"),
        industry: p.industry.clone(),
        status: match p.status.as_str() {
            "sealed" => "封板",
            "broken" => "触板未封",
            _ => "跌停",
        }
        .into(),
        first_time: hhmmss(p.first_time),
        last_time: hhmmss(p.last_time),
        open_count: p.open_count,
        seal_fund: p.seal_fund,
        consecutive: p.consecutive,
        stat: p.stat.clone(),
        turnover_rate: p.turnover_rate,
        float_cap: p.float_cap,
    }
}

pub fn topics(state: &AppState) -> TopicsDto {
    let cache = state.cache.read();
    let sealed: Vec<StockRow> = cache.pools.sealed.iter().map(pool_row).collect();
    let broken: Vec<StockRow> = cache.pools.broken.iter().map(pool_row).collect();
    TopicsDto {
        sealed_count: cache.pools.sealed_total as i64,
        broken_count: cache.pools.broken_total as i64,
        touched_count: (cache.pools.sealed_total + cache.pools.broken_total) as i64,
        limit_down_count: cache.pools.limit_down_total as i64,
        sealed,
        touched: broken.clone(),
        broken,
        updated_at: cache.pools.fetched_at,
    }
}

pub fn big_gain(state: &AppState) -> BigGainDto {
    let cache = state.cache.read();
    let threshold = state.cfg.read().metrics.big_gain_threshold;
    let now = crate::infra::now_ms();
    let pool_map: HashMap<&str, &PoolStock> = cache
        .pools
        .sealed
        .iter()
        .chain(cache.pools.broken.iter())
        .map(|p| (p.code.as_str(), p))
        .collect();
    let mut map: HashMap<String, StockRow> = HashMap::new();
    for s in cache.stocks.values() {
        if s.pct >= threshold {
            let row = pool_map.get(s.code.as_str()).map(|p| pool_row(p)).unwrap_or_else(|| stock_row(s));
            map.insert(s.code.clone(), row);
        }
    }
    for p in cache.pools.sealed.iter().chain(cache.pools.broken.iter()) {
        if p.pct >= threshold {
            map.entry(p.code.clone()).or_insert_with(|| pool_row(p));
        }
    }
    let mut rows: Vec<StockRow> = map.into_values().collect();
    rows.sort_by(|a, b| b.pct.partial_cmp(&a.pct).unwrap_or(std::cmp::Ordering::Equal));
    let sealed_count = rows.iter().filter(|r| r.status == "封板").count() as i64;
    let count = rows.len() as i64;

    let mut groups: HashMap<String, (i64, i64, f64)> = HashMap::new();
    for r in &rows {
        let key = if r.industry.is_empty() { "未分类".to_string() } else { r.industry.clone() };
        let g = groups.entry(key).or_insert((0, 0, 0.0));
        g.0 += 1;
        if r.status == "封板" {
            g.1 += 1;
        }
        g.2 += r.pct;
    }
    let mut group_rows: Vec<GroupRow> = groups
        .into_iter()
        .map(|(name, (c, l, sum))| GroupRow {
            name,
            count: c,
            limit_up: l,
            pct: if c > 0 { sum / c as f64 } else { 0.0 },
        })
        .collect();
    group_rows.sort_by(|a, b| b.count.cmp(&a.count));
    group_rows.truncate(30);

    BigGainDto {
        rows,
        groups: group_rows,
        threshold,
        count,
        sealed_count,
        updated_at: cache.updated_at,
    }
}

pub fn surge(state: &AppState) -> SurgeDto {
    let cache = state.cache.read();
    let mut rows: Vec<SectorView> = cache
        .views
        .values()
        .filter(|v| v.kind != "region")
        .cloned()
        .collect();
    rows.sort_by(|a, b| b.surge.partial_cmp(&a.surge).unwrap_or(std::cmp::Ordering::Equal));
    rows.retain(|v| v.surge > 0.01);
    let series = rows
        .first()
        .and_then(|v| cache.minute_hist.get(&v.code).cloned())
        .unwrap_or_default();
    rows.truncate(60);
    SurgeDto {
        rows,
        series,
        updated_at: cache.updated_at,
        window_minutes: 5,
    }
}
