//! 5 分钟异动分 M（可解释估算模型）。
//!
//! ```text
//! Δamount_ratio = (A_t − A_{t−5}) / max(A_{t−5}, 1)
//! Δpct          = pct_t − pct_{t−5}
//! Δup_ratio     = up_ratio_t − up_ratio_{t−5}
//! M = 100 × (0.35·norm(Δamount_ratio) + 0.25·norm(Δpct) + 0.20·norm(Δup_ratio)
//!          + 0.10·norm(Δlimit_cnt) + 0.10·norm(领涨贡献度))
//! ```

use std::collections::HashMap;

use crate::config::SurgeWeights;
use crate::domain::SectorQuote;

use super::{ranks_desc, zscore_norm, SectorMetric};

/// 5 分钟前的板块基准值。
#[derive(Clone, Copy, Debug, Default)]
pub struct Baseline {
    pub amount: f64,
    pub pct: f64,
    pub up_ratio: f64,
    pub limit_up: i64,
    pub lead_pct: f64,
}

/// 返回 (code, M, Δpct, Δup_ratio, Δlimit, Δamount_ratio)。
pub fn compute(
    quotes: &[SectorQuote],
    limits: &HashMap<String, i64>,
    baseline: &HashMap<String, Baseline>,
    weights: &SurgeWeights,
) -> Vec<(String, f64, f64, f64, i64, f64)> {
    let n = quotes.len();
    if n == 0 {
        return Vec::new();
    }
    let mut d_amt = Vec::with_capacity(n);
    let mut d_pct = Vec::with_capacity(n);
    let mut d_up = Vec::with_capacity(n);
    let mut d_lim = Vec::with_capacity(n);
    let mut lead = Vec::with_capacity(n);
    let mut valid = Vec::with_capacity(n);

    for q in quotes {
        let Some(b) = baseline.get(&q.code).copied() else {
            // 不足 5 分钟基准：不参与异动打分，避免把「无数据」包装成 50 分。
            d_amt.push(0.0);
            d_pct.push(0.0);
            d_up.push(0.0);
            d_lim.push(0.0);
            lead.push(0.0);
            valid.push(false);
            continue;
        };
        valid.push(true);
        let amt_ratio = if b.amount > 0.0 {
            (q.amount - b.amount) / b.amount.max(1.0)
        } else {
            0.0
        };
        d_amt.push(amt_ratio);
        d_pct.push(q.pct - b.pct);
        d_up.push(ratio(q.up, q.down) - b.up_ratio);
        d_lim.push((*limits.get(&q.code).unwrap_or(&0) - b.limit_up) as f64);
        lead.push(q.lead_pct);
    }

    let namt = zscore_norm(&d_amt);
    let npct = zscore_norm(&d_pct);
    let nup = zscore_norm(&d_up);
    let nlim = zscore_norm(&d_lim);
    let nlead = zscore_norm(&lead);

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        if !valid[i] {
            out.push((quotes[i].code.clone(), 0.0, 0.0, 0.0, 0, 0.0));
            continue;
        }
        let m = 100.0
            * (weights.amount_delta * namt[i]
                + weights.pct_delta * npct[i]
                + weights.up_delta * nup[i]
                + weights.limit_delta * nlim[i]
                + weights.lead * nlead[i]);
        out.push((
            quotes[i].code.clone(),
            (m * 100.0).round() / 100.0,
            d_pct[i],
            d_up[i],
            d_lim[i] as i64,
            d_amt[i],
        ));
    }
    out
}

fn ratio(up: i64, down: i64) -> f64 {
    if up + down > 0 {
        up as f64 / (up + down) as f64
    } else {
        0.5
    }
}

/// 应用异动排名，写回指标结构。
pub fn apply(
    metrics: &mut [SectorMetric],
    surges: &HashMap<String, f64>,
    deltas: &HashMap<String, (f64, f64, i64, f64)>,
) {
    for m in metrics.iter_mut() {
        m.surge = *surges.get(&m.code).unwrap_or(&0.0);
        if let Some((dp, du, dl, da)) = deltas.get(&m.code) {
            m.delta_5m = *dl;
            let _ = (dp, du, da);
        }
    }
    let values: Vec<f64> = metrics.iter().map(|m| m.surge).collect();
    let ranks = ranks_desc(&values);
    for i in 0..metrics.len() {
        metrics[i].surge_rank = ranks[i];
    }
}
