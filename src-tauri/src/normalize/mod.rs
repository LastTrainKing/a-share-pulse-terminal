//! 字段清洗与标准化：所有东方财富字段名（f2/f3/f62…）的语义映射集中在本层，
//! 业务代码不得直接使用原始字段名。

use serde_json::Value;

/// 从 JSON 中读取数值，兼容 `"-"`、空串、字符串数字。
pub fn num(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => {
            if s == "-" || s.is_empty() {
                None
            } else {
                s.parse::<f64>().ok()
            }
        }
        _ => None,
    }
}

pub fn int(v: &Value, key: &str) -> Option<i64> {
    num(v, key).map(|x| x as i64)
}

pub fn text(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

/// 四舍五入到指定小数位（A 股价格统一 2 位，交易所规则为四舍五入）。
pub fn round_half_up(x: f64, digits: u32) -> f64 {
    let factor = 10f64.powi(digits as i32);
    (x * factor + 0.5 + 1e-9).floor() / factor
}

/// ST / 退市 / 风险警示名称识别。
pub fn is_st_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    upper.contains("ST") || name.contains("退")
}

/// 板块归属识别，返回交易所板块标签。
pub fn board_label(code: &str) -> &'static str {
    if code.starts_with("688") || code.starts_with("689") {
        "科创板"
    } else if code.starts_with("300") || code.starts_with("301") {
        "创业板"
    } else if code.starts_with("8") || code.starts_with("4") || code.starts_with("92") {
        "北交所"
    } else {
        "主板"
    }
}

/// 涨停幅度：主板 10%、创业板/科创板 20%、北交所 30%、主板 ST 5%。
/// 创业板/科创板 ST 仍按 20% 处理（注册制板块规则），并在文档中说明。
pub fn limit_ratio(code: &str, name: &str) -> f64 {
    let board = board_label(code);
    if is_st_name(name) && board == "主板" {
        return 0.05;
    }
    match board {
        "创业板" | "科创板" => 0.20,
        "北交所" => 0.30,
        _ => 0.10,
    }
}

/// 涨停价（四舍五入 2 位）。
pub fn limit_price(prev_close: f64, ratio: f64) -> f64 {
    round_half_up(prev_close * (1.0 + ratio), 2)
}

/// 跌停价。
pub fn limit_down_price(prev_close: f64, ratio: f64) -> f64 {
    round_half_up(prev_close * (1.0 - ratio), 2)
}

/// 价格比较容差（分）。
const EPS: f64 = 0.0001;

/// 封板/触板判定。
pub fn seal_state(price: f64, high: f64, limit: f64) -> (bool, bool) {
    if limit <= 0.0 {
        return (false, false);
    }
    let sealed = price >= limit - EPS;
    let touched = high >= limit - EPS;
    (sealed, touched)
}

/// 涨停池状态迁移计数：封板 → 炸板 → 回封。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SealState {
    Sealed,
    Broken,
}

/// 依据「上一状态 / 当前状态」维护开板次数（本地计算，不直接信任接口字段）。
pub fn next_open_count(prev: SealState, now: SealState, prev_count: i32) -> i32 {
    match (prev, now) {
        (SealState::Sealed, SealState::Broken) => prev_count + 1,
        _ => prev_count,
    }
}

/// 板块名称归一化：去除空白与尾部罗马序号（Ⅱ/Ⅲ/Ⅰ），用于涨停池 `hybk` 与行业板块匹配。
pub fn normalize_sector_name(name: &str) -> String {
    let mut s = name.trim().to_string();
    for suffix in ["Ⅲ", "Ⅱ", "Ⅰ", "III", "II", "I"] {
        if s.ends_with(suffix) {
            s.truncate(s.len() - suffix.len());
            break;
        }
    }
    s.trim().to_string()
}

/// HHMMSS 整数转 `HH:MM:SS`。
pub fn hhmmss(v: i32) -> String {
    let h = v / 10_000;
    let m = (v / 100) % 100;
    let s = v % 100;
    format!("{h:02}:{m:02}:{s:02}")
}

/// 交易时段与日历判定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionPhase {
    PreOpen,
    Auction,
    Morning,
    Lunch,
    Afternoon,
    Closed,
}

pub fn phase_at(hour: u32, minute: u32, second: u32) -> SessionPhase {
    let hm = hour * 100 + minute;
    let hms = hour * 10000 + minute * 100 + second;
    if hms < 9_1500 {
        SessionPhase::PreOpen
    } else if hms < 9_2500 {
        SessionPhase::Auction
    } else if hms < 9_3000 {
        SessionPhase::PreOpen
    } else if hms < 11_3000 {
        SessionPhase::Morning
    } else if hms < 13_0000 {
        SessionPhase::Lunch
    } else if hms < 14_5700 {
        SessionPhase::Afternoon
    } else if hms < 15_0000 {
        SessionPhase::Auction
    } else if hm < 2400 {
        SessionPhase::Closed
    } else {
        SessionPhase::Closed
    }
}

impl SessionPhase {
    pub fn label(self) -> &'static str {
        match self {
            SessionPhase::PreOpen => "盘前",
            SessionPhase::Auction => "集合竞价",
            SessionPhase::Morning => "交易中",
            SessionPhase::Lunch => "午间休市",
            SessionPhase::Afternoon => "交易中",
            SessionPhase::Closed => "已收盘",
        }
    }
    pub fn is_trading(self) -> bool {
        matches!(self, SessionPhase::Morning | SessionPhase::Afternoon)
    }
    pub fn is_live_ish(self) -> bool {
        matches!(
            self,
            SessionPhase::Auction | SessionPhase::Morning | SessionPhase::Afternoon
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_price_rules() {
        // 主板 10%
        assert_eq!(limit_price(10.00, limit_ratio("600000", "浦发银行")), 11.00);
        // 四舍五入：9.99 × 1.1 = 10.989 → 10.99
        assert_eq!(limit_price(9.99, 0.10), 10.99);
        // 创业板 20%
        assert_eq!(limit_ratio("300750", "宁德时代"), 0.20);
        assert_eq!(limit_price(100.0, 0.20), 120.0);
        // 科创板 20%
        assert_eq!(limit_ratio("688981", "中芯国际"), 0.20);
        // 北交所 30%
        assert_eq!(limit_ratio("832000", "北交所样本"), 0.30);
        assert_eq!(limit_price(10.0, 0.30), 13.0);
        // 主板 ST 5%
        assert_eq!(limit_ratio("600001", "*ST样本"), 0.05);
        assert_eq!(limit_price(10.0, 0.05), 10.50);
    }

    #[test]
    fn seal_state_machine() {
        let limit = 11.0;
        assert_eq!(seal_state(11.0, 11.0, limit), (true, true));
        assert_eq!(seal_state(10.5, 11.0, limit), (false, true));
        assert_eq!(seal_state(10.5, 10.8, limit), (false, false));
        assert_eq!(
            next_open_count(SealState::Sealed, SealState::Broken, 0),
            1
        );
        assert_eq!(
            next_open_count(SealState::Broken, SealState::Sealed, 1),
            1
        );
    }

    #[test]
    fn sector_name_normalization() {
        assert_eq!(normalize_sector_name("IT服务Ⅱ"), "IT服务");
        assert_eq!(normalize_sector_name("半导体"), "半导体");
        assert_eq!(normalize_sector_name("美容护理Ⅲ"), "美容护理");
    }

    #[test]
    fn session_boundaries() {
        assert_eq!(phase_at(9, 15, 0), SessionPhase::Auction);
        assert_eq!(phase_at(9, 30, 0), SessionPhase::Morning);
        assert_eq!(phase_at(11, 30, 0), SessionPhase::Lunch);
        assert_eq!(phase_at(13, 0, 1), SessionPhase::Afternoon);
        assert_eq!(phase_at(14, 57, 0), SessionPhase::Auction);
        assert_eq!(phase_at(15, 0, 0), SessionPhase::Closed);
        assert!(phase_at(10, 0, 0).is_trading());
    }
}
