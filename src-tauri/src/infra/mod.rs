//! 共享基础设施：请求节流、熔断健康度、退避抖动。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::Serialize;

/// 按「请求类别」维度施加最小间隔，避免同一类请求过快。
#[derive(Default)]
pub struct Throttle {
    last: Mutex<HashMap<String, Instant>>,
}

impl Throttle {
    pub async fn acquire(&self, class: &str, min_interval_ms: u64) {
        let wait = {
            let mut last = self.last.lock();
            let now = Instant::now();
            let earliest = last
                .get(class)
                .map(|t| *t + Duration::from_millis(min_interval_ms));
            let wait = earliest
                .filter(|e| *e > now)
                .map(|e| e.duration_since(now))
                .unwrap_or(Duration::ZERO);
            last.insert(class.to_string(), now + wait);
            wait
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }
}

/// 单个接口类别的健康度。
#[derive(Clone, Debug)]
struct EndpointState {
    consecutive_failures: u32,
    circuit_until: Option<Instant>,
    last_latency_ms: u32,
    last_error: Option<String>,
    last_ok_at: Option<i64>,
    requests: u64,
    failures: u64,
}

impl Default for EndpointState {
    fn default() -> Self {
        EndpointState {
            consecutive_failures: 0,
            circuit_until: None,
            last_latency_ms: 0,
            last_error: None,
            last_ok_at: None,
            requests: 0,
            failures: 0,
        }
    }
}

/// 熔断 + 健康度。连续 5 次失败进入 60s 熔断。
#[derive(Default)]
pub struct Health {
    map: Mutex<HashMap<String, EndpointState>>,
    generation: AtomicU64,
}

const CIRCUIT_THRESHOLD: u32 = 5;
const CIRCUIT_SECS: u64 = 60;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthView {
    pub class: String,
    pub label: String,
    pub ok: bool,
    pub consecutive_failures: u32,
    pub circuit_open: bool,
    pub last_latency_ms: u32,
    pub last_error: Option<String>,
    pub last_ok_at: Option<i64>,
    pub requests: u64,
    pub failures: u64,
}

fn label_of(class: &str) -> String {
    match class {
        "sector" => "板块列表",
        "stock" => "全市场快照",
        "pool" => "涨停/炸板池",
        "index" => "指数行情",
        "calendar" => "交易日历",
        "member" => "板块成分股",
        _ => class,
    }
    .to_string()
}

impl Health {
    pub fn can_request(&self, class: &str) -> bool {
        let map = self.map.lock();
        match map.get(class).and_then(|s| s.circuit_until) {
            Some(until) => Instant::now() >= until,
            None => true,
        }
    }

    pub fn begin(&self, class: &str) {
        let mut map = self.map.lock();
        let st = map.entry(class.to_string()).or_default();
        st.requests += 1;
        if let Some(until) = st.circuit_until {
            if Instant::now() >= until {
                st.circuit_until = None;
                st.consecutive_failures = 0;
            }
        }
    }

    pub fn success(&self, class: &str, latency: Duration) {
        let mut map = self.map.lock();
        let st = map.entry(class.to_string()).or_default();
        st.consecutive_failures = 0;
        st.circuit_until = None;
        st.last_latency_ms = latency.as_millis() as u32;
        st.last_ok_at = Some(now_ms());
        st.last_error = None;
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn failure(&self, class: &str, err: &str) {
        let mut map = self.map.lock();
        let st = map.entry(class.to_string()).or_default();
        st.consecutive_failures += 1;
        st.failures += 1;
        st.last_error = Some(err.chars().take(180).collect());
        if st.consecutive_failures >= CIRCUIT_THRESHOLD {
            st.circuit_until = Some(Instant::now() + Duration::from_secs(CIRCUIT_SECS));
        }
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    pub fn view(&self) -> Vec<HealthView> {
        let map = self.map.lock();
        let mut out = Vec::new();
        for (class, st) in map.iter() {
            let circuit_open = st
                .circuit_until
                .map(|u| Instant::now() < u)
                .unwrap_or(false);
            out.push(HealthView {
                class: class.clone(),
                label: label_of(class),
                ok: st.consecutive_failures == 0 && !circuit_open,
                consecutive_failures: st.consecutive_failures,
                circuit_open,
                last_latency_ms: st.last_latency_ms,
                last_error: st.last_error.clone(),
                last_ok_at: st.last_ok_at,
                requests: st.requests,
                failures: st.failures,
            });
        }
        out.sort_by(|a, b| a.class.cmp(&b.class));
        out
    }

    pub fn any_circuit_open(&self) -> bool {
        let map = self.map.lock();
        map.values()
            .any(|s| s.circuit_until.map(|u| Instant::now() < u).unwrap_or(false))
    }
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 指数退避：1s/2s/4s，叠加 ±20% 抖动。
pub fn backoff_duration(attempt: u32) -> Duration {
    let base = 1000u64 * 2u64.saturating_pow(attempt.min(3));
    let jitter = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 % 1000)
        .unwrap_or(0);
    let delta = (jitter as f64 / 1000.0 - 0.5) * 0.4; // -0.2 ~ +0.2
    Duration::from_millis((base as f64 * (1.0 + delta)) as u64)
}

/// 共享的并发闸门（单主机最大并发）。
pub type Gate = Arc<tokio::sync::Semaphore>;
