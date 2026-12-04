//! Prometheus metrics in the text exposition format.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Upper bounds of the `valkyr_ingest_seconds` histogram buckets.
pub const INGEST_BUCKETS: [f64; 10] = [
    0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.5, 2.5,
];

#[derive(Debug, Default)]
struct Histogram {
    counts: [u64; INGEST_BUCKETS.len()],
    count: u64,
    sum: f64,
}

/// Service counters.
#[derive(Debug, Default)]
pub struct Metrics {
    events: AtomicU64,
    webhook_ok: AtomicU64,
    webhook_failed: AtomicU64,
    webhook_dropped: AtomicU64,
    matches_active: AtomicU64,
    sessions_active: AtomicU64,
    verdicts: Mutex<BTreeMap<String, u64>>,
    flags: Mutex<BTreeMap<String, u64>>,
    requests: Mutex<BTreeMap<u16, u64>>,
    ingest: Mutex<Histogram>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

impl Metrics {
    /// Counts ingested events.
    pub fn add_events(&self, n: u64) {
        self.events.fetch_add(n, Ordering::Relaxed);
    }
    /// Counts a verdict by action name.
    pub fn add_verdict(&self, action: &str) {
        *lock(&self.verdicts).entry(action.to_string()).or_default() += 1;
    }
    /// Counts a flag by rule.
    pub fn add_flag(&self, rule: &str) {
        *lock(&self.flags).entry(rule.to_string()).or_default() += 1;
    }
    /// Counts an HTTP response by status.
    pub fn add_request(&self, status: u16) {
        *lock(&self.requests).entry(status).or_default() += 1;
    }
    /// Counts a webhook delivery outcome (after the last attempt).
    pub fn add_webhook(&self, ok: bool) {
        if ok {
            self.webhook_ok.fetch_add(1, Ordering::Relaxed);
        } else {
            self.webhook_failed.fetch_add(1, Ordering::Relaxed);
        }
    }
    /// Counts a webhook dropped because the queue was full.
    pub fn add_webhook_dropped(&self) {
        self.webhook_dropped.fetch_add(1, Ordering::Relaxed);
    }
    /// Sets the live match gauge.
    pub fn set_matches(&self, n: usize) {
        self.matches_active.store(n as u64, Ordering::Relaxed);
    }
    /// Sets the live session gauge.
    pub fn set_sessions(&self, n: usize) {
        self.sessions_active.store(n as u64, Ordering::Relaxed);
    }
    /// Records the duration of one telemetry batch.
    pub fn observe_ingest(&self, seconds: f64) {
        let mut h = lock(&self.ingest);
        for (i, b) in INGEST_BUCKETS.iter().enumerate() {
            if seconds <= *b {
                h.counts[i] += 1;
            }
        }
        h.count += 1;
        h.sum += seconds;
    }
    /// Webhook deliveries that succeeded (for tests and health checks).
    pub fn webhook_ok(&self) -> u64 {
        self.webhook_ok.load(Ordering::Relaxed)
    }
    /// Webhook deliveries that failed for good.
    pub fn webhook_failed(&self) -> u64 {
        self.webhook_failed.load(Ordering::Relaxed)
    }

    /// Renders all metrics.
    pub fn render(&self) -> String {
        let mut o = String::new();
        let counter = |o: &mut String, name: &str, help: &str, v: u64| {
            let _ = writeln!(o, "# HELP {name} {help}\n# TYPE {name} counter\n{name} {v}");
        };
        counter(
            &mut o,
            "valkyr_events_total",
            "Telemetry events ingested.",
            self.events.load(Ordering::Relaxed),
        );
        let _ = writeln!(o, "# HELP valkyr_verdicts_total Verdicts by chosen action.\n# TYPE valkyr_verdicts_total counter");
        for (k, v) in lock(&self.verdicts).iter() {
            let _ = writeln!(o, "valkyr_verdicts_total{{action=\"{}\"}} {v}", escape(k));
        }
        let _ = writeln!(
            o,
            "# HELP valkyr_flags_total Flags by rule.\n# TYPE valkyr_flags_total counter"
        );
        for (k, v) in lock(&self.flags).iter() {
            let _ = writeln!(o, "valkyr_flags_total{{rule=\"{}\"}} {v}", escape(k));
        }
        let _ = writeln!(o, "# HELP valkyr_webhook_deliveries_total Webhook deliveries by final status.\n# TYPE valkyr_webhook_deliveries_total counter");
        let _ = writeln!(
            o,
            "valkyr_webhook_deliveries_total{{status=\"ok\"}} {}",
            self.webhook_ok.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            o,
            "valkyr_webhook_deliveries_total{{status=\"failed\"}} {}",
            self.webhook_failed.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            o,
            "valkyr_webhook_deliveries_total{{status=\"dropped\"}} {}",
            self.webhook_dropped.load(Ordering::Relaxed)
        );
        let _ = writeln!(o, "# HELP valkyr_http_responses_total HTTP responses by status code.\n# TYPE valkyr_http_responses_total counter");
        for (k, v) in lock(&self.requests).iter() {
            let _ = writeln!(o, "valkyr_http_responses_total{{code=\"{k}\"}} {v}");
        }
        let _ = writeln!(
            o,
            "# HELP valkyr_matches_active Live match engines.\n# TYPE valkyr_matches_active gauge\nvalkyr_matches_active {}",
            self.matches_active.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            o,
            "# HELP valkyr_sessions_active Live client sessions.\n# TYPE valkyr_sessions_active gauge\nvalkyr_sessions_active {}",
            self.sessions_active.load(Ordering::Relaxed)
        );
        let h = lock(&self.ingest);
        let _ = writeln!(o, "# HELP valkyr_ingest_seconds Time to process one telemetry batch.\n# TYPE valkyr_ingest_seconds histogram");
        for (i, b) in INGEST_BUCKETS.iter().enumerate() {
            let _ = writeln!(
                o,
                "valkyr_ingest_seconds_bucket{{le=\"{b}\"}} {}",
                h.counts[i]
            );
        }
        let _ = writeln!(o, "valkyr_ingest_seconds_bucket{{le=\"+Inf\"}} {}", h.count);
        let _ = writeln!(o, "valkyr_ingest_seconds_sum {}", h.sum);
        let _ = writeln!(o, "valkyr_ingest_seconds_count {}", h.count);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders() {
        let m = Metrics::default();
        m.add_events(3);
        m.add_verdict("kick");
        m.add_flag("movement.speed");
        m.add_flag("a\"b");
        m.add_webhook(true);
        m.add_request(200);
        m.set_matches(2);
        m.observe_ingest(0.003);
        let t = m.render();
        assert!(t.contains("valkyr_events_total 3"));
        assert!(t.contains("valkyr_verdicts_total{action=\"kick\"} 1"));
        assert!(t.contains("valkyr_flags_total{rule=\"movement.speed\"} 1"));
        assert!(t.contains("valkyr_flags_total{rule=\"a\\\"b\"} 1"));
        assert!(t.contains("valkyr_webhook_deliveries_total{status=\"ok\"} 1"));
        assert!(t.contains("valkyr_matches_active 2"));
        assert!(t.contains("valkyr_ingest_seconds_bucket{le=\"0.005\"} 1"));
        assert!(t.contains("valkyr_ingest_seconds_bucket{le=\"0.0025\"} 0"));
        assert!(t.contains("valkyr_ingest_seconds_count 1"));
    }
}
