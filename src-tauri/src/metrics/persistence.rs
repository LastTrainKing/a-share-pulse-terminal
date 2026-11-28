//! 持续性评分与分类。
//!
//! ```text
//! S = 0.35×在榜时长占比 + 0.25×排名稳定度 + 0.20×上涨家数占比
//!   + 0.10×涨停+大涨贡献 + 0.10×异动持续
//! ```

use std::collections::HashMap;

use crate::config::PersistenceThresholds;

use super::{mean, slope, std_dev, SectorMetric};

pub struct PersistenceInput<'a> {
    pub rank_hist: &'a HashMap<String, Vec<usize>>,
    pub surge_hist: &'a HashMap<String, Vec<f64>>,
    /// 板块成分股家数（上涨+下跌）
    pub member_counts: &'a HashMap<String, i64>,
    pub thresholds: &'a PersistenceThresholds,
}

pub fn apply(metrics: &mut [SectorMetric], input: &PersistenceInput<'_>) {
    for m in metrics.iter_mut() {
        let hist = input.rank_hist.get(&m.code);
        let surge_hist = input.surge_hist.get(&m.code);

        let (in_top, stability, sl) = match hist {
            Some(h) if h.len() >= 3 => {
                let vals: Vec<f64> = h.iter().map(|r| *r as f64).collect();
                let in_top = h.iter().filter(|r| **r <= 10).count() as f64 / h.len() as f64;
                let sd = std_dev(&vals);
                let stability = (1.0 - (sd / 20.0).min(1.0)).clamp(0.0, 1.0);
                (in_top, stability, slope(&vals))
            }
            _ => (0.0, 0.0, 0.0),
        };

        let members = input.member_counts.get(&m.code).copied().unwrap_or(0).max(0) as f64;
        let contribution = if members > 0.0 {
            ((m.limit_up * 2 + m.big_gain) as f64 / members).min(1.0)
        } else {
            0.0
        };
        let surge_ratio = match surge_hist {
            Some(h) if h.len() >= 3 => h.iter().filter(|v| **v > 60.0).count() as f64 / h.len() as f64,
            _ => 0.0,
        };

        let s = 100.0
            * (0.35 * in_top + 0.25 * stability + 0.20 * m.up_ratio + 0.10 * contribution + 0.10 * surge_ratio);
        m.persistence = (s * 100.0).round() / 100.0;
        m.rank_slope = sl;
        m.persistence_class = classify(s, std_dev_of(hist), sl, m.surge, input.thresholds);
    }
}

fn std_dev_of(hist: Option<&Vec<usize>>) -> f64 {
    match hist {
        Some(h) if h.len() >= 3 => std_dev(&h.iter().map(|r| *r as f64).collect::<Vec<_>>()),
        _ => 999.0,
    }
}

pub fn classify(score: f64, rank_std: f64, rank_slope: f64, surge: f64, th: &PersistenceThresholds) -> String {
    if score >= th.strong_score && rank_std < th.strong_std {
        "持续走强型".into()
    } else if score >= th.rising_score && rank_slope < 0.0 {
        "逐渐走强型".into()
    } else if score < th.pulse_score && surge > th.pulse_surge {
        "短时脉冲型".into()
    } else if score < th.fade_score && rank_slope > 0.0 {
        "冲高回落型".into()
    } else {
        "观察型".into()
    }
}

/// 排名位移（近 5 分钟 vs 当前），正数表示名次上升。
pub fn delta_5m(hist: Option<&Vec<usize>>, current: usize) -> i64 {
    match hist {
        Some(h) if h.len() >= 5 => {
            let old = h[h.len() - 5] as i64;
            old - current as i64
        }
        _ => 0,
    }
}

/// 平均名次（用于展示）。
pub fn avg_rank(hist: Option<&Vec<usize>>) -> f64 {
    match hist {
        Some(h) if !h.is_empty() => mean(&h.iter().map(|r| *r as f64).collect::<Vec<_>>()),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PersistenceThresholds;

    #[test]
    fn classification_rules() {
        let th = PersistenceThresholds::default();
        assert_eq!(classify(75.0, 1.0, 0.5, 20.0, &th), "持续走强型");
        assert_eq!(classify(65.0, 8.0, -0.8, 20.0, &th), "逐渐走强型");
        assert_eq!(classify(40.0, 9.0, 0.0, 90.0, &th), "短时脉冲型");
        assert_eq!(classify(50.0, 9.0, 0.8, 10.0, &th), "冲高回落型");
        assert_eq!(classify(55.0, 9.0, 0.0, 10.0, &th), "观察型");
    }
}
