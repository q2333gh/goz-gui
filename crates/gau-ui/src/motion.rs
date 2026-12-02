//! UI / chart timing：对齐 Argus `resources/motion.json` + theme `t-med` / `t-slow`。

use std::sync::OnceLock;
use std::time::Duration;

use serde_json::Value;

fn design() -> &'static Value {
    static MOTION: OnceLock<Value> = OnceLock::new();
    MOTION.get_or_init(|| {
        serde_json::from_str(include_str!("../../../resources/motion.json"))
            .expect("resources/motion.json")
    })
}

fn f64_key(key: &str, default: f64) -> f64 {
    design()
        .get(key)
        .and_then(|v| v.as_f64())
        .unwrap_or(default)
}

/// Argus `chartLagIntervals`.
pub fn chart_lag_intervals() -> f64 {
    f64_key("chartLagIntervals", 2.0)
}

/// Argus `chartLagSlackMs`.
pub fn chart_lag_slack_ms() -> f64 {
    f64_key("chartLagSlackMs", 250.0)
}

pub fn sample_interval_ms() -> f64 {
    f64_key("sampleIntervalMs", 500.0)
}

pub fn chart_samples() -> usize {
    f64_key("chartSamples", 60.0) as usize
}

/// `chartLagIntervals × interval + chartLagSlackMs`.
pub fn display_lag_ms() -> f64 {
    chart_lag_intervals() * sample_interval_ms() + chart_lag_slack_ms()
}

/// Theme / Fluent `t-med`（167ms）——控件态过渡。
pub fn t_med_ms() -> u64 {
    f64_key("t-med", 167.0) as u64
}

/// Theme / Fluent `t-slow`（250ms）——页面进入 / 慢过渡。
pub fn t_slow_ms() -> u64 {
    f64_key("t-slow", 250.0) as u64
}

pub fn page_transition() -> Duration {
    Duration::from_millis(f64_key("pageTransitionMs", t_slow_ms() as f64) as u64)
}

pub fn width_glide() -> Duration {
    Duration::from_millis(f64_key("widthGlideMs", 240.0) as u64)
}

pub fn t_med() -> Duration {
    Duration::from_millis(t_med_ms())
}

pub fn t_slow() -> Duration {
    Duration::from_millis(t_slow_ms())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lag_matches_argus_formula() {
        assert!((display_lag_ms() - 1250.0).abs() < 1e-9);
    }

    #[test]
    fn transition_tokens_match_theme() {
        assert_eq!(t_med_ms(), 167);
        assert_eq!(t_slow_ms(), 250);
        assert_eq!(page_transition(), Duration::from_millis(250));
    }

    #[test]
    fn chart_samples_locked() {
        assert_eq!(chart_samples(), 60);
        assert!((chart_lag_intervals() - 2.0).abs() < 1e-9);
        assert!((chart_lag_slack_ms() - 250.0).abs() < 1e-9);
    }
}
