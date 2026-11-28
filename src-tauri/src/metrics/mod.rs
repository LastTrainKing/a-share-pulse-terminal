//! 指标计算层：热度 H、涨幅分 P、综合分 S、异动分 M、持续性评分、主归属。
//!
//! 所有指标先做跨板块横截面标准化：
//! `z = (x-mean)/std`，截断到 [-3,3]，再映射到 [0,1]；
//! 有界比例（上涨家数占比）直接使用，不做 z-score。

pub mod attribution;
pub mod counts;
pub mod heat;
pub mod persistence;
pub mod surge;

use std::collections::HashMap;

/// 单个板块的完整指标结果（内部结构，最终合并进 `SectorView`）。
#[derive(Clone, Default, Debug)]
pub struct SectorMetric {
    pub code: String,
    pub limit_up: i64,
    pub big_gain: i64,
    pub up_ratio: f64,
    pub amount_delta: f64,
    pub amount_delta_ratio: f64,
    pub median_pct: f64,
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
    pub rank_slope: f64,
    pub coverage: String,
}

/// 横截面 z-score → [0,1]。标准差为 0 时全部取 0.5。
pub fn zscore_norm(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    if n == 0 {
        return Vec::new();
    }
    let mean = values.iter().sum::<f64>() / n as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
    let std = var.sqrt();
    if std < 1e-12 {
        return vec![0.5; n];
    }
    values
        .iter()
        .map(|v| {
            let z = ((v - mean) / std).clamp(-3.0, 3.0);
            (z + 3.0) / 6.0
        })
        .collect()
}

/// 降序排名（1 起，值相同取最小名次）。
pub fn ranks_desc(values: &[f64]) -> Vec<usize> {
    let n = values.len();
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|a, b| values[*b].partial_cmp(&values[*a]).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = vec![0usize; n];
    let mut rank = 1usize;
    for (pos, i) in idx.iter().enumerate() {
        if pos > 0 && (values[*i] - values[idx[pos - 1]]).abs() < 1e-9 {
            out[*i] = out[idx[pos - 1]];
        } else {
            out[*i] = rank;
        }
        rank += 1;
    }
    out
}

pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

pub fn std_dev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    (values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
}

/// 简单线性回归斜率（x 为样本序号）。
pub fn slope(values: &[f64]) -> f64 {
    let n = values.len();
    if n < 2 {
        return 0.0;
    }
    let xm = (n as f64 - 1.0) / 2.0;
    let ym = mean(values);
    let mut num = 0.0;
    let mut den = 0.0;
    for (i, y) in values.iter().enumerate() {
        let x = i as f64 - xm;
        num += x * (y - ym);
        den += x * x;
    }
    if den.abs() < 1e-12 {
        0.0
    } else {
        num / den
    }
}

/// 排名直方图（用于持续性评分）。
pub type RankHistory = HashMap<String, Vec<usize>>;
