//! Default-off shadow-adapter contract helpers with fail-closed semantics.

pub const DEFAULT_SHADOW_FLAG: &str = "AGENTHARBOR_RS_SDK_SHADOW";

/// Parse the shadow-mode feature flag value.
///
/// Defaults strictly to `false` (`=0`) for `None`, empty strings, `"0"`,
/// `"false"`, `"no"`, `"off"`, and any unrecognized value.
pub fn parse_shadow_mode(raw: Option<&str>) -> bool {
    let Some(value) = raw else {
        return false;
    };
    let normalized = value.trim().to_ascii_lowercase();
    matches!(normalized.as_str(), "1" | "true" | "yes" | "on")
}

/// Compare authoritative Python domain validation outcome against a shadow Rust result.
///
/// Returns `(status, detail)` where `status` is one of:
/// - `"skip"` (shadow flag disabled)
/// - `"declined"` (Rust declined via `rs_handled == false`)
/// - `"match"` (exact agreement on accept/reject and value when accepted)
/// - `"mismatch"` (divergence detected)
pub fn compare_domain_shadow(
    flag_raw: Option<&str>,
    py_ok: bool,
    py_val: &str,
    rs_handled: bool,
    rs_ok: bool,
    rs_val: &str,
) -> (&'static str, String) {
    if !parse_shadow_mode(flag_raw) {
        return ("skip", "shadow_disabled".to_string());
    }
    if !rs_handled {
        return ("declined", "native_declined_fail_closed".to_string());
    }
    if py_ok != rs_ok {
        return (
            "mismatch",
            format!("ok_mismatch:py={py_ok}:rs={rs_ok}"),
        );
    }
    if py_ok && py_val != rs_val {
        return (
            "mismatch",
            format!("value_mismatch:py={py_val}:rs={rs_val}"),
        );
    }
    ("match", "ok".to_string())
}

/// Compare authoritative Python parameter validation outcome against a shadow Rust result.
pub fn compare_params_shadow(
    flag_raw: Option<&str>,
    py_ok: bool,
    py_canonical: &str,
    rs_handled: bool,
    rs_ok: bool,
    rs_canonical: &str,
) -> (&'static str, String) {
    compare_domain_shadow(
        flag_raw,
        py_ok,
        py_canonical,
        rs_handled,
        rs_ok,
        rs_canonical,
    )
}

/// Deterministically serialize key-value pairs as sorted `k=v&...`.
pub fn normalize_canonical_pairs(pairs: &[(String, String)]) -> String {
    let mut sorted: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.cmp(b.1)));
    let mut out = String::new();
    for (idx, (k, v)) in sorted.iter().enumerate() {
        if idx > 0 {
            out.push('&');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    out
}
