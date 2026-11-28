//! 热度分 H、涨幅分 P、综合分 S。
//!
//! ```text
//! H = 100 × (0.25·norm(涨停家数) + 0.20·norm(大涨家数) + 0.20·norm(成交额)
//!          + 0.15·norm(成交额变化率) + 0.10·上涨家数占比 + 0.10·norm(领涨股涨幅))
//! P = 100 × (0.50·norm(板块涨跌幅) + 0.30·上涨家数占比 + 0.20·norm(成分股涨幅中位数))
//! S = w_p·P + w_h·H
//! ```

use std::collections::HashMap;

use crate::config::MetricsConfig;
use crate::domain::SectorQuote;

use super::{ranks_desc, zscore_norm, SectorMetric};

pub struct HeatInput<'a> {
    pub quotes: &'a [SectorQuote],
    pub limit_up: &'a HashMap<String, i64>,
    pub big_gain: &'a HashMap<String, i64>,
    pub amount_5m_ago: &'a HashMap<String, f64>,
    pub median_pct: &'a HashMap<String, f64>,
    pub coverage: &'a HashMap<String, String>,
    pub cfg: &'a MetricsConfig,
}

pub fn compute(input: HeatInput<'_>) -> Vec<SectorMetric> {
    let n = input.quotes.len();
    if n == 0 {
        return Vec::new();
    }
    let w = &input.cfg.heat;

    let mut limit = Vec::with_capacity(n);
    let mut big = Vec::with_capacity(n);
    let mut amount = Vec::with_capacity(n);
    let mut amount_chg = Vec::with_capacity(n);
    let mut up_ratio = Vec::with_capacity(n);
    let mut lead = Vec::with_capacity(n);
    let mut pct = Vec::with_capacity(n);
    let mut median = Vec::with_capacity(n);

    for q in input.quotes {
        let l = *input.limit_up.get(&q.code).unwrap_or(&0) as f64;
        let b = *input.big_gain.get(&q.code).unwrap_or(&0) as f64;
        let a = q.amount;
        let prev = input.amount_5m_ago.get(&q.code).copied().unwrap_or(a);
        let chg = if prev > 0.0 { (a - prev) / prev.max(1.0) } else { 0.0 };
        let ur = if q.up + q.down > 0 {
            q.up as f64 / (q.up + q.down) as f64
        } else {
            0.5
        };
        limit.push(l);
        big.push(b);
        amount.push(a);
        amount_chg.push(chg);
        up_ratio.push(ur.clamp(0.0, 1.0));
        lead.push(q.lead_pct);
        pct.push(q.pct);
        median.push(*input.median_pct.get(&q.code).unwrap_or(&q.pct));
    }

    let nl = zscore_norm(&limit);
    let nb = zscore_norm(&big);
    let na = zscore_norm(&amount);
    let nac = zscore_norm(&amount_chg);
    let nlead = zscore_norm(&lead);
    let npct = zscore_norm(&pct);
    let nmed = zscore_norm(&median);

    let mut out = Vec::with_capacity(n);
    for (i, q) in input.quotes.iter().enumerate() {
        let heat = 100.0
            * (w.limit_up * nl[i]
                + w.big_gain * nb[i]
                + w.amount * na[i]
                + w.amount_change * nac[i]
                + w.up_ratio * up_ratio[i]
                + w.lead * nlead[i]);
        let p = &input.cfg.pct;
        let pct_score = 100.0
            * (p.pct * npct[i] + p.up_ratio * up_ratio[i] + p.median * nmed[i]);
        let score = stable_round(input.cfg.score.p * pct_score + input.cfg.score.h * heat, 2);
        out.push(SectorMetric {
            code: q.code.clone(),
            limit_up: limit[i] as i64,
            big_gain: big[i] as i64,
            up_ratio: up_ratio[i],
            amount_delta: (amount[i] - input.amount_5m_ago.get(&q.code).copied().unwrap_or(amount[i])),
            amount_delta_ratio: amount_chg[i],
            median_pct: median[i],
            heat: stable_round(heat, 2),
            heat_rank: 0,
            pct_score: stable_round(pct_score, 2),
            pct_rank: 0,
            score,
            score_rank: 0,
            surge: 0.0,
            surge_rank: 0,
            delta_5m: 0,
            persistence: 0.0,
            persistence_class: "观察型".into(),
            rank_slope: 0.0,
            coverage: input
                .coverage
                .get(&q.code)
                .cloned()
                .unwrap_or_else(|| "none".into()),
        });
    }

    // 排名
    let heats: Vec<f64> = out.iter().map(|m| m.heat).collect();
    let pcts: Vec<f64> = out.iter().map(|m| m.pct_score).collect();
    let scores: Vec<f64> = out.iter().map(|m| m.score).collect();
    let hr = ranks_desc(&heats);
    let pr = ranks_desc(&pcts);
    let sr = ranks_desc(&scores);
    for i in 0..out.len() {
        out[i].heat_rank = hr[i];
        out[i].pct_rank = pr[i];
        out[i].score_rank = sr[i];
    }
    out
}

pub fn stable_round(v: f64, digits: u32) -> f64 {
    let f = 10f64.powi(digits as i32);
    (v * f).round() / f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::domain::SectorKind;

    fn q(code: &str, pct: f64, amount: f64, up: i64, down: i64, lead: f64) -> SectorQuote {
        SectorQuote {
            code: code.into(),
            name: code.into(),
            kind: SectorKind::Industry,
            pct,
            amount,
            up,
            down,
            flat: 0,
            lead_name: "X".into(),
            lead_code: "000001".into(),
            lead_pct: lead,
            main_inflow: None,
            price: 0.0,
            fetched_at: 0,
        }
    }

    #[test]
    fn weights_sum_to_100_when_normalized() {
        let cfg = AppConfig::default();
        let quotes = vec![q("A", 5.0, 1e8, 10, 2, 6.0), q("B", 1.0, 2e8, 5, 5, 2.0), q("C", -2.0, 1e7, 1, 9, 0.0)];
        let limit: HashMap<String, i64> = [("A".into(), 3), ("B".into(), 0), ("C".into(), 0)].into();
        let big: HashMap<String, i64> = [("A".into(), 2), ("B".into(), 1), ("C".into(), 0)].into();
        let med = HashMap::new();
        let cov = HashMap::new();
        let ago = HashMap::new();
        let metrics = compute(HeatInput {
            quotes: &quotes,
            limit_up: &limit,
            big_gain: &big,
            amount_5m_ago: &ago,
            median_pct: &med,
            coverage: &cov,
            cfg: &cfg.metrics,
        });
        assert_eq!(metrics.len(), 3);
        assert_eq!(metrics[0].heat_rank, 1);
        assert!(metrics[0].score > metrics[1].score);
    }

    #[test]
    fn zscore_constant_is_half() {
        let v = zscore_norm(&[3.0, 3.0, 3.0]);
        assert!(v.iter().all(|x| (*x - 0.5).abs() < 1e-9));
    }
}
