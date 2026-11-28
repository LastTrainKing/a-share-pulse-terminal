//! 事件识别：封板 / 炸板 / 首触板 / 首进 TOP10 / 排名骤变 / 成交额突增。

use crate::config::AppConfig;
use crate::domain::views::{BumpPoint, BumpRow, MarketMinute};
use crate::domain::{Event, MinutePoint};
use crate::normalize::hhmmss;

use super::MarketCache;

const MAX_EVENTS: usize = 240;

fn push(
    cache: &mut MarketCache,
    kind: &str,
    level: &str,
    code: &str,
    name: &str,
    before: f64,
    after: f64,
    text: String,
) {
    cache.event_seq += 1;
    let e = Event {
        id: cache.event_seq,
        ts: crate::infra::now_ms(),
        day: cache.day.clone(),
        minute: chrono::Local::now().format("%H:%M").to_string(),
        kind: kind.into(),
        level: level.into(),
        object_code: code.into(),
        object_name: name.into(),
        before,
        after,
        text,
        source: "eastmoney+local".into(),
    };
    cache.events.push_front(e);
    while cache.events.len() > MAX_EVENTS {
        cache.events.pop_back();
    }
}

/// 涨停池刷新后：识别首触板、封板、炸板。
pub fn on_pools(cache: &mut MarketCache) {
    if cache.pools.ok_sealed {
        for p in cache.pools.sealed.clone() {
            let key = format!("s:{}", p.code);
            if cache.seen_pool.contains(&key) {
                continue;
            }
            let seen_before = cache.seen_pool.contains(&format!("b:{}", p.code));
            cache.seen_pool.insert(key);
            if !seen_before {
                push(
                    cache,
                    "first_touch",
                    "info",
                    &p.code,
                    &p.name,
                    p.price,
                    p.price,
                    format!("{} 首次触及涨停 {}", p.name, p.price),
                );
            }
            push(
                cache,
                "sealed",
                "hot",
                &p.code,
                &p.name,
                p.price,
                p.price,
                format!(
                    "{} 封板 {}，首封 {}，封单 {:.0}万",
                    p.name,
                    p.price,
                    hhmmss(p.first_time),
                    p.seal_fund.unwrap_or(0.0) / 10_000.0
                ),
            );
        }
    }
    if cache.pools.ok_broken {
        for p in cache.pools.broken.clone() {
            let key = format!("b:{}", p.code);
            if cache.seen_pool.contains(&key) {
                continue;
            }
            let seen_sealed = cache.seen_pool.contains(&format!("s:{}", p.code));
            cache.seen_pool.insert(key);
            if !seen_sealed {
                push(
                    cache,
                    "first_touch",
                    "info",
                    &p.code,
                    &p.name,
                    p.limit_price,
                    p.price,
                    format!("{} 触及涨停后回落（炸板）", p.name),
                );
            }
            push(
                cache,
                "broken",
                "warn",
                &p.code,
                &p.name,
                p.limit_price,
                p.price,
                format!("{} 炸板，现价 {}（{:.2}%）", p.name, p.price, p.pct),
            );
        }
    }
}

/// 分钟边界：排名/成交额/涨停数事件 + 排名历史、异动历史、分钟序列、时间轴。
pub fn on_minute(cache: &mut MarketCache, minute: &str, cfg: &AppConfig) {
    let threshold = cfg.metrics.big_gain_threshold;
    let now = chrono::Local::now();
    let emit_events = !matches!(now.format("%w").to_string().as_str(), "0" | "6")
        && crate::normalize::phase_at(
            now.format("%H").to_string().parse().unwrap_or(0),
            now.format("%M").to_string().parse().unwrap_or(0),
            now.format("%S").to_string().parse().unwrap_or(0),
        )
        .is_trading();
    let views: Vec<crate::domain::views::SectorView> = cache.views.values().cloned().collect();
    let mut emitted = 0usize;

    for v in &views {
        let prev_rank = cache
            .rank_hist
            .get(&v.code)
            .and_then(|h| h.last().copied())
            .unwrap_or(v.heat_rank);

        if emit_events && prev_rank > 10 && v.heat_rank <= 10 {
            push(
                cache,
                "enter_top10",
                "hot",
                &v.code,
                &v.name,
                prev_rank as f64,
                v.heat_rank as f64,
                format!("{} 首进热度 TOP10（第 {} 名）", v.name, v.heat_rank),
            );
            emitted += 1;
        } else if emit_events && prev_rank.saturating_sub(v.heat_rank) >= 7 {
            push(
                cache,
                "rank_up",
                "info",
                &v.code,
                &v.name,
                prev_rank as f64,
                v.heat_rank as f64,
                format!("{} 热度排名骤升 {}→{}", v.name, prev_rank, v.heat_rank),
            );
            emitted += 1;
        } else if emit_events && v.heat_rank.saturating_sub(prev_rank) >= 7 {
            push(
                cache,
                "rank_down",
                "warn",
                &v.code,
                &v.name,
                prev_rank as f64,
                v.heat_rank as f64,
                format!("{} 热度排名骤降 {}→{}", v.name, prev_rank, v.heat_rank),
            );
            emitted += 1;
        }

        if emit_events && emitted < 40 && v.amount_delta_ratio >= 0.5 {
            push(
                cache,
                "amount_surge",
                "info",
                &v.code,
                &v.name,
                v.amount - v.amount_delta_5m,
                v.amount,
                format!("{} 5 分钟成交额突增 {:+.1}%", v.name, v.amount_delta_ratio * 100.0),
            );
            emitted += 1;
        }

        // 历史采样
        cache.rank_hist.entry(v.code.clone()).or_default().push(v.heat_rank);
        if let Some(h) = cache.rank_hist.get_mut(&v.code) {
            while h.len() > 60 {
                h.remove(0);
            }
        }
        cache.surge_hist.entry(v.code.clone()).or_default().push(v.surge);
        if let Some(h) = cache.surge_hist.get_mut(&v.code) {
            while h.len() > 60 {
                h.remove(0);
            }
        }
        cache.minute_hist.entry(v.code.clone()).or_default().push(MinutePoint {
            minute: minute.to_string(),
            pct: v.pct,
            amount: v.amount,
            heat: v.heat,
            pct_score: v.pct_score,
            score: v.score,
            surge: v.surge,
            up: v.up,
            down: v.down,
            limit_up: v.limit_up,
            big_gain: v.big_gain,
        });
        if let Some(h) = cache.minute_hist.get_mut(&v.code) {
            if h.len() > 300 {
                h.remove(0);
            }
        }
    }

    // 市场分钟序列
    cache.market_hist.push(MarketMinute {
        minute: minute.to_string(),
        up: cache.market.up,
        down: cache.market.down,
        flat: cache.market.flat,
        limit_up: cache.market.limit_up,
        limit_down: cache.market.limit_down,
        broken: cache.market.broken,
        high5: cache.market.high5,
        high8: cache.market.high8,
        amount: cache.market.amount,
    });
    if cache.market_hist.len() > 300 {
        cache.market_hist.remove(0);
    }

    // 排名时间轴：行业热度 TOP10
    let mut top: Vec<&crate::domain::views::SectorView> = cache
        .views
        .values()
        .filter(|v| v.kind == "industry")
        .collect();
    top.sort_by(|a, b| b.heat.partial_cmp(&a.heat).unwrap_or(std::cmp::Ordering::Equal));
    let rows: Vec<BumpRow> = top
        .iter()
        .take(10)
        .map(|v| BumpRow {
            code: v.code.clone(),
            name: v.name.clone(),
            rank: v.heat_rank,
        })
        .collect();
    cache.bump.push_back(BumpPoint { minute: minute.to_string(), rows });
    while cache.bump.len() > 60 {
        cache.bump.pop_front();
    }

    let _ = threshold;
}
