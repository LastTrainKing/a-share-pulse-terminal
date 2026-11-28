//! 涨停 / 大涨计数（按板块主归属口径），不依赖接口「是否涨停」字段。
//!
//! - 行业板块：涨停数优先使用涨停池 `hybk` 实时计数；大涨数来自全市场扫描。
//! - 概念板块：使用概念成分股索引 ∩ 当前封板/大涨集合。
//! - 地域板块：暂不提供涨停/大涨拆分（覆盖率标注 `none`）。

use std::collections::{HashMap, HashSet};

use crate::domain::{SectorKind, SectorQuote, StockQuote};
use crate::normalize::normalize_sector_name;

pub struct CountInputs<'a> {
    pub kind: SectorKind,
    pub quotes: &'a [SectorQuote],
    pub stocks: &'a HashMap<String, StockQuote>,
    /// 当前封板股票代码（来自涨停池，实时）
    pub sealed_codes: &'a HashSet<String>,
    /// 当前大涨股票代码集合
    pub big_codes: &'a HashSet<String>,
    /// 涨停池按行业名称聚合
    pub pool_by_industry: &'a HashMap<String, i64>,
    /// 概念成分股索引
    pub concept_members: &'a HashMap<String, HashSet<String>>,
    /// 概念索引是否已建（coverage）
    pub concept_ready: &'a HashSet<String>,
}

pub struct CountResult {
    pub limit_up: HashMap<String, i64>,
    pub big_gain: HashMap<String, i64>,
    pub coverage: HashMap<String, String>,
    pub big_codes: HashSet<String>,
}

/// 计算某类板块的涨停数、大涨数。
pub fn compute(inputs: &CountInputs<'_>) -> CountResult {
    let mut limit_up = HashMap::new();
    let mut big_gain = HashMap::new();
    let mut coverage = HashMap::new();

    for q in inputs.quotes {
        let (l, b, cov) = match inputs.kind {
            SectorKind::Industry => {
                let key = normalize_sector_name(&q.name);
                let l = inputs.pool_by_industry.get(&key).copied().unwrap_or(0);
                let b = count_by_industry(inputs.stocks, &q.name, inputs.big_codes);
                (l, b, "full".to_string())
            }
            SectorKind::Concept => match inputs.concept_members.get(&q.code) {
                Some(members) => {
                    let l = members.iter().filter(|c| inputs.sealed_codes.contains(*c)).count() as i64;
                    let b = members.iter().filter(|c| inputs.big_codes.contains(*c)).count() as i64;
                    (l, b, "full".to_string())
                }
                None => (0, 0, "none".to_string()),
            },
            SectorKind::Region => (0, 0, "none".to_string()),
        };
        limit_up.insert(q.code.clone(), l);
        big_gain.insert(q.code.clone(), b);
        let cov = if cov == "full" && inputs.kind == SectorKind::Concept && !inputs.concept_ready.contains(&q.code) {
            "partial".to_string()
        } else {
            cov
        };
        coverage.insert(q.code.clone(), cov);
    }

    CountResult {
        limit_up,
        big_gain,
        coverage,
        big_codes: inputs.big_codes.clone(),
    }
}

fn count_by_industry(stocks: &HashMap<String, StockQuote>, industry: &str, big: &HashSet<String>) -> i64 {
    let mut n = 0;
    for (code, s) in stocks {
        if s.industry == industry && big.contains(code) {
            n += 1;
        }
    }
    n
}

/// 从全市场扫描结果计算大涨集合。
pub fn big_gain_codes(stocks: &HashMap<String, StockQuote>, threshold: f64) -> HashSet<String> {
    stocks
        .values()
        .filter(|s| s.pct >= threshold)
        .map(|s| s.code.clone())
        .collect()
}

/// 涨停池行业聚合。
pub fn pool_industry_counts(pool_industries: &[(String, i64)]) -> HashMap<String, i64> {
    let mut map = HashMap::new();
    for (name, n) in pool_industries {
        *map.entry(normalize_sector_name(name)).or_insert(0) += n;
    }
    map
}
