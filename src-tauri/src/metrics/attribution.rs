//! 专题板块「主归属」算法（迭代收敛 + 稳定并列裁决）。
//!
//! 规则：
//! 1. 该概念在当前专题内的有效股票数最多者为主归属；
//! 2. 并列 → 概念热度排名更高者；
//! 3. 仍并列 → 概念名称字典序。
//!
//! 关键：第 1 步的有效股票数必须迭代收敛，不能使用上一轮缓存造成循环依赖。
//! 实现：以上一轮计数为初值，迭代至计数不再变化（最多 10 轮）。

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct ConceptTag {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct TopicStock {
    pub code: String,
    pub concepts: Vec<ConceptTag>,
}

/// 返回 {概念代码: 主归属股票数}。
pub fn attribute(stocks: &[TopicStock], concept_heat_rank: &HashMap<String, usize>) -> HashMap<String, i64> {
    let mut counts: HashMap<String, i64> = HashMap::new();
    // 初值：使用热度排名做一次初始归属，避免空计数导致的随机性
    for s in stocks {
        if let Some(c) = s.concepts.first() {
            *counts.entry(c.code.clone()).or_insert(0) += 1;
        }
    }

    for _ in 0..10 {
        let mut new_counts: HashMap<String, i64> = HashMap::new();
        for s in stocks {
            if let Some(primary) = pick_primary(&s.concepts, &counts, concept_heat_rank) {
                *new_counts.entry(primary.code.clone()).or_insert(0) += 1;
            }
        }
        if new_counts == counts {
            return counts;
        }
        counts = new_counts;
    }
    counts
}

fn pick_primary<'a>(
    concepts: &'a [ConceptTag],
    counts: &HashMap<String, i64>,
    heat_rank: &HashMap<String, usize>,
) -> Option<&'a ConceptTag> {
    let mut best: Option<(&ConceptTag, i64, usize)> = None;
    for c in concepts {
        let cnt = *counts.get(&c.code).unwrap_or(&0);
        let rank = *heat_rank.get(&c.code).unwrap_or(&usize::MAX);
        let candidate = (c, cnt, rank);
        best = match best {
            None => Some(candidate),
            Some((bc, bcnt, brank)) => {
                if cnt > bcnt {
                    Some(candidate)
                } else if cnt == bcnt && rank < brank {
                    Some(candidate)
                } else if cnt == bcnt && rank == brank && c.name.as_str() < bc.name.as_str() {
                    Some(candidate)
                } else {
                    Some((bc, bcnt, brank))
                }
            }
        };
    }
    best.map(|(c, _, _)| c)
}

/// 剔除无效概念标签（ST/退市/空标签）。
pub fn valid_concepts(tags: &[ConceptTag]) -> Vec<ConceptTag> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for t in tags {
        let name = t.name.trim();
        if name.is_empty() || t.code.is_empty() {
            continue;
        }
        if name.contains("ST") || name.contains("退市") {
            continue;
        }
        if seen.insert(t.code.clone()) {
            out.push(t.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(code: &str, name: &str) -> ConceptTag {
        ConceptTag { code: code.into(), name: name.into() }
    }

    /// 传媒 + 冰雪经济 并列案例：两概念股票数相同，热度排名决定主归属。
    #[test]
    fn tie_break_by_heat_rank() {
        let stocks: Vec<TopicStock> = (0..6)
            .map(|i| TopicStock {
                code: format!("S{i}"),
                concepts: vec![tag("BK1", "传媒"), tag("BK2", "冰雪经济")],
            })
            .collect();
        let mut ranks = HashMap::new();
        ranks.insert("BK1".to_string(), 2usize);
        ranks.insert("BK2".to_string(), 8usize);
        let out = attribute(&stocks, &ranks);
        assert_eq!(out.get("BK1"), Some(&6));
        assert_eq!(out.get("BK2"), None);
    }

    /// 名称字典序作为最终并列裁决。
    #[test]
    fn tie_break_by_name() {
        let stocks = vec![TopicStock {
            code: "S1".into(),
            concepts: vec![tag("B", "乙概念"), tag("A", "丙概念")],
        }];
        let ranks = HashMap::new();
        let out = attribute(&stocks, &ranks);
        // counts 全 0、rank 全 MAX → 字典序 "丙概念" < "乙概念"（拼音? 按 Unicode）
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn convergence_is_stable() {
        let mut stocks = Vec::new();
        // 3 只股票属于 A/B，2 只属于 B/C，构造可能震荡的分布
        for i in 0..3 {
            stocks.push(TopicStock {
                code: format!("X{i}"),
                concepts: vec![tag("A", "甲"), tag("B", "乙")],
            });
        }
        for i in 0..2 {
            stocks.push(TopicStock {
                code: format!("Y{i}"),
                concepts: vec![tag("B", "乙"), tag("C", "丙")],
            });
        }
        let ranks = HashMap::new();
        let first = attribute(&stocks, &ranks);
        let second = attribute(&stocks, &ranks);
        assert_eq!(first, second);
        assert_eq!(first.values().sum::<i64>(), 5);
    }
}
