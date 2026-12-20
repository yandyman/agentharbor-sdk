//! Deterministic latency summary statistics and benchmark referee.

/// Summary statistics for a non-empty slice of nanosecond latency samples.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchSummary {
    pub count: usize,
    pub min_ns: u64,
    pub p50_ns: u64,
    pub p95_ns: u64,
    pub max_ns: u64,
    pub mean_ns: f64,
}

fn nearest_rank_percentile(sorted: &[u64], pct_num: usize, pct_den: usize) -> u64 {
    let len = sorted.len();
    if len == 0 || pct_den == 0 {
        return 0;
    }
    let rank = (len.saturating_mul(pct_num).saturating_add(pct_den.saturating_sub(1))) / pct_den;
    let idx = rank.saturating_sub(1).min(len.saturating_sub(1));
    sorted.get(idx).copied().unwrap_or(0)
}

/// Computes deterministic summary statistics over nanosecond latency samples.
pub fn summarize_samples_ns(samples: &[u64]) -> Option<BenchSummary> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let count = sorted.len();
    let min_ns = sorted.first().copied().unwrap_or(0);
    let max_ns = sorted.last().copied().unwrap_or(0);
    let p50_ns = nearest_rank_percentile(&sorted, 50, 100);
    let p95_ns = nearest_rank_percentile(&sorted, 95, 100);
    let total: u128 = sorted.iter().map(|&v| u128::from(v)).sum();
    let mean_ns = (total as f64) / (count as f64);

    Some(BenchSummary {
        count,
        min_ns,
        p50_ns,
        p95_ns,
        max_ns,
        mean_ns,
    })
}

/// Evaluates candidate p50 latency relative to baseline p50 latency.
///
/// Returns `(verdict, baseline_p50_ns, candidate_p50_ns, ratio)` where verdict is:
/// - `"invalid"`: empty inputs, non-positive baseline p50, or invalid threshold.
/// - `"pass"`: `ratio <= 1.0`.
/// - `"warn"`: `1.0 < ratio <= max_regression_ratio`.
/// - `"fail"`: `ratio > max_regression_ratio`.
pub fn evaluate_referee(
    baseline_ns: &[u64],
    candidate_ns: &[u64],
    max_regression_ratio: f64,
) -> (&'static str, f64, f64, f64) {
    if !max_regression_ratio.is_finite() || max_regression_ratio <= 0.0 {
        return ("invalid", 0.0, 0.0, 0.0);
    }
    let Some(base) = summarize_samples_ns(baseline_ns) else {
        return ("invalid", 0.0, 0.0, 0.0);
    };
    let Some(cand) = summarize_samples_ns(candidate_ns) else {
        return ("invalid", 0.0, 0.0, 0.0);
    };
    let base_p50 = base.p50_ns as f64;
    let cand_p50 = cand.p50_ns as f64;
    if base_p50 <= 0.0 {
        return ("invalid", base_p50, cand_p50, 0.0);
    }
    let ratio = cand_p50 / base_p50;
    let verdict = if ratio <= 1.0 {
        "pass"
    } else if ratio <= max_regression_ratio {
        "warn"
    } else {
        "fail"
    };
    (verdict, base_p50, cand_p50, ratio)
}
