#![forbid(unsafe_code)]

//! Pure-Rust Wave 2 stress corpus, default-off shadow adapter helpers,
//! and benchmark referee for `agentharbor-sdk`.
//!
//! Every exported PyO3 function wraps execution in `std::panic::catch_unwind`
//! and returns a fail-closed `(handled, value)` tuple.

pub mod bench;
pub mod corpus;
pub mod shadow;

use pyo3::prelude::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[pyfunction]
fn default_shadow_flag_name() -> (bool, String) {
    match catch_unwind(|| shadow::DEFAULT_SHADOW_FLAG.to_string()) {
        Ok(name) => (true, name),
        Err(_) => (false, String::new()),
    }
}

#[pyfunction]
#[pyo3(signature = (raw=None))]
fn parse_shadow_mode(raw: Option<String>) -> (bool, bool) {
    match catch_unwind(AssertUnwindSafe(|| shadow::parse_shadow_mode(raw.as_deref()))) {
        Ok(enabled) => (true, enabled),
        Err(_) => (false, false),
    }
}

#[pyfunction]
#[pyo3(signature = (flag_raw, py_ok, py_val, rs_handled, rs_ok, rs_val))]
fn compare_domain_shadow(
    flag_raw: Option<String>,
    py_ok: bool,
    py_val: String,
    rs_handled: bool,
    rs_ok: bool,
    rs_val: String,
) -> (bool, (String, String)) {
    match catch_unwind(AssertUnwindSafe(|| {
        let (status, detail) = shadow::compare_domain_shadow(
            flag_raw.as_deref(),
            py_ok,
            &py_val,
            rs_handled,
            rs_ok,
            &rs_val,
        );
        (status.to_string(), detail)
    })) {
        Ok(res) => (true, res),
        Err(_) => (false, ("declined".to_string(), "panic_caught".to_string())),
    }
}

#[pyfunction]
#[pyo3(signature = (flag_raw, py_ok, py_canonical, rs_handled, rs_ok, rs_canonical))]
fn compare_params_shadow(
    flag_raw: Option<String>,
    py_ok: bool,
    py_canonical: String,
    rs_handled: bool,
    rs_ok: bool,
    rs_canonical: String,
) -> (bool, (String, String)) {
    match catch_unwind(AssertUnwindSafe(|| {
        let (status, detail) = shadow::compare_params_shadow(
            flag_raw.as_deref(),
            py_ok,
            &py_canonical,
            rs_handled,
            rs_ok,
            &rs_canonical,
        );
        (status.to_string(), detail)
    })) {
        Ok(res) => (true, res),
        Err(_) => (false, ("declined".to_string(), "panic_caught".to_string())),
    }
}

#[pyfunction]
fn normalize_canonical_pairs(pairs: Vec<(String, String)>) -> (bool, String) {
    match catch_unwind(AssertUnwindSafe(|| shadow::normalize_canonical_pairs(&pairs))) {
        Ok(serialized) => (true, serialized),
        Err(_) => (false, String::new()),
    }
}

#[pyfunction]
fn generate_domain_stress_corpus(seed: u64, count: usize) -> (bool, Vec<(String, String, bool)>) {
    match catch_unwind(AssertUnwindSafe(|| corpus::generate_domain_stress_corpus(seed, count))) {
        Ok(vectors) => (true, vectors),
        Err(_) => (false, Vec::new()),
    }
}

#[pyfunction]
fn generate_param_stress_corpus(
    seed: u64,
    count: usize,
) -> (bool, Vec<(String, String, String, bool)>) {
    match catch_unwind(AssertUnwindSafe(|| corpus::generate_param_stress_corpus(seed, count))) {
        Ok(vectors) => (true, vectors),
        Err(_) => (false, Vec::new()),
    }
}

#[pyfunction]
fn corpus_fingerprint(items: Vec<String>) -> (bool, u64) {
    match catch_unwind(AssertUnwindSafe(|| corpus::corpus_fingerprint(&items))) {
        Ok(fp) => (true, fp),
        Err(_) => (false, 0),
    }
}

#[pyfunction]
fn summarize_samples_ns(samples: Vec<u64>) -> (bool, Option<(usize, u64, u64, u64, u64, f64)>) {
    match catch_unwind(AssertUnwindSafe(|| {
        bench::summarize_samples_ns(&samples).map(|s| {
            (s.count, s.min_ns, s.p50_ns, s.p95_ns, s.max_ns, s.mean_ns)
        })
    })) {
        Ok(summary) => (true, summary),
        Err(_) => (false, None),
    }
}

#[pyfunction]
fn evaluate_referee(
    baseline_ns: Vec<u64>,
    candidate_ns: Vec<u64>,
    max_regression_ratio: f64,
) -> (bool, (String, f64, f64, f64)) {
    match catch_unwind(AssertUnwindSafe(|| {
        let (verdict, base_p50, cand_p50, ratio) =
            bench::evaluate_referee(&baseline_ns, &candidate_ns, max_regression_ratio);
        (verdict.to_string(), base_p50, cand_p50, ratio)
    })) {
        Ok(res) => (true, res),
        Err(_) => (false, ("invalid".to_string(), 0.0, 0.0, 0.0)),
    }
}

#[pymodule]
fn sdk_wave2_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(default_shadow_flag_name, m)?)?;
    m.add_function(wrap_pyfunction!(parse_shadow_mode, m)?)?;
    m.add_function(wrap_pyfunction!(compare_domain_shadow, m)?)?;
    m.add_function(wrap_pyfunction!(compare_params_shadow, m)?)?;
    m.add_function(wrap_pyfunction!(normalize_canonical_pairs, m)?)?;
    m.add_function(wrap_pyfunction!(generate_domain_stress_corpus, m)?)?;
    m.add_function(wrap_pyfunction!(generate_param_stress_corpus, m)?)?;
    m.add_function(wrap_pyfunction!(corpus_fingerprint, m)?)?;
    m.add_function(wrap_pyfunction!(summarize_samples_ns, m)?)?;
    m.add_function(wrap_pyfunction!(evaluate_referee, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shadow_flag_defaults_off() {
        assert!(!shadow::parse_shadow_mode(None));
        assert!(!shadow::parse_shadow_mode(Some("")));
        assert!(!shadow::parse_shadow_mode(Some("0")));
        assert!(!shadow::parse_shadow_mode(Some("false")));
        assert!(!shadow::parse_shadow_mode(Some("maybe")));
        assert!(shadow::parse_shadow_mode(Some("1")));
        assert!(shadow::parse_shadow_mode(Some(" TRUE ")));
        assert!(shadow::parse_shadow_mode(Some("yes")));
        assert!(shadow::parse_shadow_mode(Some("on")));
    }

    #[test]
    fn shadow_compare_semantics() {
        assert_eq!(
            shadow::compare_domain_shadow(Some("0"), true, "example.com", true, true, "example.com").0,
            "skip"
        );
        assert_eq!(
            shadow::compare_domain_shadow(Some("1"), true, "example.com", false, false, "").0,
            "declined"
        );
        assert_eq!(
            shadow::compare_domain_shadow(Some("1"), true, "example.com", true, true, "example.com").0,
            "match"
        );
        assert_eq!(
            shadow::compare_domain_shadow(Some("1"), true, "example.com", true, false, "").0,
            "mismatch"
        );
    }

    #[test]
    fn canonical_pairs_sorted() {
        let pairs = vec![
            ("b".to_string(), "2".to_string()),
            ("a".to_string(), "1".to_string()),
        ];
        assert_eq!(shadow::normalize_canonical_pairs(&pairs), "a=1&b=2");
    }

    #[test]
    fn corpus_is_deterministic_and_capped() {
        let a = corpus::generate_domain_stress_corpus(42, 60);
        let b = corpus::generate_domain_stress_corpus(42, 60);
        assert_eq!(a, b);
        assert_eq!(a.len(), 60);

        let params = corpus::generate_param_stress_corpus(99, 50);
        assert_eq!(params.len(), 50);
    }

    #[test]
    fn bench_referee_verdicts() {
        let base = vec![100, 100, 100, 100];
        let faster = vec![80, 90, 95, 100];
        let slower_warn = vec![110, 110, 110, 110];
        let slower_fail = vec![150, 150, 150, 150];

        assert_eq!(bench::evaluate_referee(&base, &faster, 1.15).0, "pass");
        assert_eq!(bench::evaluate_referee(&base, &slower_warn, 1.15).0, "warn");
        assert_eq!(bench::evaluate_referee(&base, &slower_fail, 1.15).0, "fail");
        assert_eq!(bench::evaluate_referee(&[], &faster, 1.15).0, "invalid");
    }
}
