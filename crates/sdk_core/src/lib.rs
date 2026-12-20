#![forbid(unsafe_code)]

use pyo3::prelude::*;
use pyo3::types::{PyBool, PyString};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub const DOMAIN_PATTERN: &str =
    r"^[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9-]{0,61}[A-Za-z0-9])?)+$";

pub const BLOCKED_TLDS: &[&str] = &[
    "localhost",
    "local",
    "localdomain",
    "internal",
    "intranet",
    "lan",
    "home",
    "corp",
    "private",
    "invalid",
    "arpa",
    "onion",
];

pub const BLOCKED_URL_HOSTS: &[&str] = &["localhost", "localhost.localdomain"];

pub const RECALL_CATEGORIES: &[&str] = &["consumer", "vehicle", "food", "drug", "device"];

pub const ECOSYSTEMS: &[&str] = &[
    "pypi", "npm", "go", "cargo", "maven", "nuget", "rubygems",
];

fn is_valid_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    let first_ok = bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit();
    let last_ok = bytes[bytes.len() - 1].is_ascii_lowercase()
        || bytes[bytes.len() - 1].is_ascii_digit();
    if !first_ok || !last_ok {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn has_forbidden_domain_char(s: &str) -> bool {
    s.bytes().any(|b| {
        b.is_ascii_whitespace()
            || matches!(b, b'/' | b'\\' | b':' | b'@' | b'?' | b'#' | b'[' | b']' | b'%')
    })
}

/// Pure-Rust mirror of `agentharbor.domain.validate_domain`.
/// Returns `Ok(normalized)` for valid bare public hostnames and `Err(())` otherwise.
pub fn validate_domain_rs(raw: &str) -> Result<String, ()> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let d = trimmed.strip_suffix('.').unwrap_or(&trimmed);
    if d.is_empty() || d.len() > 253 {
        return Err(());
    }
    if !d.is_ascii() || has_forbidden_domain_char(d) {
        return Err(());
    }
    let labels: Vec<&str> = d.split('.').collect();
    if labels.len() < 2 || !labels.iter().all(|lbl| is_valid_label(lbl)) {
        return Err(());
    }
    let tld = *labels.last().ok_or(())?;
    if !tld.bytes().any(|b| b.is_ascii_lowercase()) || BLOCKED_TLDS.contains(&tld) {
        return Err(());
    }
    let all_alpha = tld.bytes().all(|b| b.is_ascii_lowercase());
    if !all_alpha && !tld.starts_with("xn--") {
        return Err(());
    }
    Ok(d.to_string())
}

fn validate_text_rs(value: &str, min_len: usize, max_len: usize) -> Result<String, ()> {
    let v = value.trim();
    let char_len = v.chars().count();
    if char_len < min_len || char_len > max_len {
        return Err(());
    }
    Ok(v.to_string())
}

fn is_valid_ticker_rs(t: &str) -> bool {
    let bytes = t.as_bytes();
    if bytes.is_empty() || bytes.len() > 10 {
        return false;
    }
    if !bytes[0].is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'-')
}

fn is_ascii_digits(s: &str, min_len: usize, max_len: usize) -> bool {
    let len = s.len();
    len >= min_len && len <= max_len && s.bytes().all(|b| b.is_ascii_digit())
}

fn parse_bounded_int_str(raw: &str, lo: i64, hi: i64) -> Result<String, ()> {
    let s = raw.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    let n = s.parse::<i64>().map_err(|_| ())?;
    if n < lo || n > hi {
        return Err(());
    }
    Ok(n.to_string())
}

fn is_valid_pages_rs(p: &str) -> bool {
    if p.is_empty() {
        return false;
    }
    for part in p.split(',') {
        if part.is_empty() {
            return false;
        }
        let mut iter = part.split('-');
        let start = match iter.next() {
            Some(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s,
            _ => return false,
        };
        if let Some(end) = iter.next() {
            if end.is_empty() || !end.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            if iter.next().is_some() {
                return false;
            }
        }
        let _ = start;
    }
    true
}

fn is_ipv4_global(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    // 0.0.0.0/8 (unspecified / "this host")
    if o[0] == 0 {
        return false;
    }
    // 10.0.0.0/8 (RFC1918 private)
    if o[0] == 10 {
        return false;
    }
    // 100.64.0.0/10 (RFC6598 shared CGNAT)
    if o[0] == 100 && (o[1] & 0xC0) == 64 {
        return false;
    }
    // 127.0.0.0/8 (loopback)
    if o[0] == 127 {
        return false;
    }
    // 169.254.0.0/16 (link-local)
    if o[0] == 169 && o[1] == 254 {
        return false;
    }
    // 172.16.0.0/12 (RFC1918 private)
    if o[0] == 172 && (o[1] & 0xF0) == 16 {
        return false;
    }
    // 192.0.0.0/24 (IETF protocol assignments, except 192.0.0.9/10)
    if o[0] == 192 && o[1] == 0 && o[2] == 0 && o[3] != 9 && o[3] != 10 {
        return false;
    }
    // 192.0.2.0/24 (TEST-NET-1)
    if o[0] == 192 && o[1] == 0 && o[2] == 2 {
        return false;
    }
    // 192.168.0.0/16 (RFC1918 private)
    if o[0] == 192 && o[1] == 168 {
        return false;
    }
    // 198.18.0.0/15 (benchmarking)
    if o[0] == 198 && (o[1] == 18 || o[1] == 19) {
        return false;
    }
    // 198.51.100.0/24 (TEST-NET-2)
    if o[0] == 198 && o[1] == 51 && o[2] == 100 {
        return false;
    }
    // 203.0.113.0/24 (TEST-NET-3)
    if o[0] == 203 && o[1] == 0 && o[2] == 113 {
        return false;
    }
    // 224.0.0.0/4 (multicast) and 240.0.0.0/4 (reserved / broadcast)
    if o[0] >= 224 {
        return false;
    }
    true
}

fn is_ipv6_global(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    let segs = ip.segments();
    // fe80::/10 link-local
    if (segs[0] & 0xFFC0) == 0xFE80 {
        return false;
    }
    // fc00::/7 unique local
    if (segs[0] & 0xFE00) == 0xFC00 {
        return false;
    }
    // 2001:db8::/32 documentation
    if segs[0] == 0x2001 && segs[1] == 0x0DB8 {
        return false;
    }
    // ::ffff:0:0/96 IPv4-mapped
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_ipv4_global(v4);
    }
    // Only consider global unicast 2000::/3 in fast-path; decline others to Python.
    (segs[0] & 0xE000) == 0x2000
}

fn extract_http_host_rs(url: &str) -> Result<String, ()> {
    let lower = url.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return Err(());
    };
    let end = rest
        .find(|c: char| matches!(c, '/' | '?' | '#'))
        .unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.bytes().any(|b| b.is_ascii_whitespace()) {
        return Err(());
    }
    // Fail closed if userinfo is present.
    if authority.contains('@') {
        return Err(());
    }
    let host_part = if let Some(after_bracket) = authority.strip_prefix('[') {
        let close = after_bracket.find(']').ok_or(())?;
        let ipv6_host = &after_bracket[..close];
        let trailing = &after_bracket[close + 1..];
        if !trailing.is_empty() && !trailing.starts_with(':') {
            return Err(());
        }
        ipv6_host
    } else if let Some(colon) = authority.find(':') {
        &authority[..colon]
    } else {
        authority
    };
    let normalized = host_part.trim().trim_end_matches('.');
    if normalized.is_empty() {
        return Err(());
    }
    Ok(normalized.to_string())
}

pub fn sec_company_params_rs(
    ticker: Option<&str>,
    cik: Option<&str>,
    filings: Option<&str>,
    forms: Option<&str>,
) -> Result<HashMap<String, String>, ()> {
    if ticker.is_some() == cik.is_some() {
        return Err(());
    }
    let mut out = HashMap::new();
    if let Some(raw_t) = ticker {
        let t = validate_text_rs(raw_t, 1, 10)?;
        if !is_valid_ticker_rs(&t) {
            return Err(());
        }
        out.insert("ticker".to_string(), t);
    }
    if let Some(raw_c) = cik {
        let c = raw_c.trim();
        if !is_ascii_digits(c, 1, 10) {
            return Err(());
        }
        out.insert("cik".to_string(), c.to_string());
    }
    if let Some(raw_f) = filings {
        let f = parse_bounded_int_str(raw_f, 0, 25)?;
        out.insert("filings".to_string(), f);
    }
    if let Some(raw_forms) = forms {
        let f = validate_text_rs(raw_forms, 1, 120)?;
        out.insert("forms".to_string(), f);
    }
    Ok(out)
}

pub fn recalls_params_rs(
    category: &str,
    query: Option<&str>,
    make: Option<&str>,
    model: Option<&str>,
    year: Option<&str>,
    limit: Option<&str>,
) -> Result<HashMap<String, String>, ()> {
    let cat = category.trim().to_ascii_lowercase();
    if !RECALL_CATEGORIES.contains(&cat.as_str()) {
        return Err(());
    }
    let mut out = HashMap::new();
    out.insert("category".to_string(), cat.clone());
    if cat == "vehicle" {
        if query.is_some() {
            return Err(());
        }
        let m_make = make.ok_or(())?;
        let m_model = model.ok_or(())?;
        let m_year = year.ok_or(())?;
        let y = m_year.trim();
        if !is_ascii_digits(y, 4, 4) {
            return Err(());
        }
        out.insert("make".to_string(), validate_text_rs(m_make, 1, 50)?);
        out.insert("model".to_string(), validate_text_rs(m_model, 1, 50)?);
        out.insert("year".to_string(), y.to_string());
    } else {
        if make.is_some() || model.is_some() || year.is_some() {
            return Err(());
        }
        let q = query.ok_or(())?;
        out.insert("query".to_string(), validate_text_rs(q, 2, 100)?);
    }
    if let Some(raw_lim) = limit {
        out.insert("limit".to_string(), parse_bounded_int_str(raw_lim, 1, 25)?);
    }
    Ok(out)
}

pub fn package_check_params_rs(
    ecosystem: &str,
    name: &str,
    version: Option<&str>,
) -> Result<HashMap<String, String>, ()> {
    let eco = ecosystem.trim().to_ascii_lowercase();
    if !ECOSYSTEMS.contains(&eco.as_str()) {
        return Err(());
    }
    let mut out = HashMap::new();
    out.insert("ecosystem".to_string(), eco);
    out.insert("name".to_string(), validate_text_rs(name, 1, 214)?);
    if let Some(v) = version {
        out.insert("version".to_string(), validate_text_rs(v, 1, 100)?);
    }
    Ok(out)
}

pub fn pdf_extract_params_rs(
    url: &str,
    pages: Option<&str>,
) -> Result<HashMap<String, String>, ()> {
    let u = validate_text_rs(url, 1, 2048)?;
    let host = extract_http_host_rs(&u)?;
    if BLOCKED_URL_HOSTS.contains(&host.as_str()) {
        return Err(());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let global = match ip {
            IpAddr::V4(v4) => is_ipv4_global(v4),
            IpAddr::V6(v6) => is_ipv6_global(v6),
        };
        if !global {
            return Err(());
        }
    } else {
        let labels: Vec<&str> = host.split('.').collect();
        let last = *labels.last().ok_or(())?;
        if labels.len() < 2 || BLOCKED_TLDS.contains(&last) {
            return Err(());
        }
    }
    let mut out = HashMap::new();
    out.insert("url".to_string(), u);
    if let Some(raw_pages) = pages {
        let p = validate_text_rs(raw_pages, 1, 80)?.replace(' ', "");
        if !is_valid_pages_rs(&p) {
            return Err(());
        }
        out.insert("pages".to_string(), p);
    }
    Ok(out)
}

fn extract_int_or_str(obj: &Bound<'_, PyAny>) -> Option<String> {
    if obj.is_instance_of::<PyBool>() {
        return None;
    }
    if let Ok(s) = obj.extract::<String>() {
        return Some(s);
    }
    if let Ok(n) = obj.extract::<i64>() {
        return Some(n.to_string());
    }
    None
}

#[pyfunction]
fn domain_pattern() -> (bool, String) {
    match catch_unwind(|| DOMAIN_PATTERN.to_string()) {
        Ok(pat) => (true, pat),
        Err(_) => (false, String::new()),
    }
}

#[pyfunction]
fn recall_categories() -> (bool, Vec<String>) {
    match catch_unwind(|| RECALL_CATEGORIES.iter().map(|s| (*s).to_string()).collect()) {
        Ok(list) => (true, list),
        Err(_) => (false, Vec::new()),
    }
}

#[pyfunction]
fn ecosystems() -> (bool, Vec<String>) {
    match catch_unwind(|| ECOSYSTEMS.iter().map(|s| (*s).to_string()).collect()) {
        Ok(list) => (true, list),
        Err(_) => (false, Vec::new()),
    }
}

#[pyfunction]
fn validate_domain(value: &Bound<'_, PyAny>) -> (bool, Option<String>) {
    if !value.is_instance_of::<PyString>() {
        return (false, None);
    }
    let raw = match value.extract::<String>() {
        Ok(s) => s,
        Err(_) => return (false, None),
    };
    match catch_unwind(AssertUnwindSafe(|| validate_domain_rs(&raw))) {
        Ok(Ok(normalized)) => (true, Some(normalized)),
        _ => (false, None),
    }
}

#[pyfunction]
#[pyo3(signature = (ticker=None, cik=None, filings=None, forms=None))]
fn sec_company_params(
    ticker: Option<&Bound<'_, PyAny>>,
    cik: Option<&Bound<'_, PyAny>>,
    filings: Option<&Bound<'_, PyAny>>,
    forms: Option<&Bound<'_, PyAny>>,
) -> (bool, Option<HashMap<String, String>>) {
    let t_str = match ticker {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    let c_str = match cik {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match extract_int_or_str(obj) {
            Some(s) => Some(s),
            None => return (false, None),
        },
    };
    let f_str = match filings {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match extract_int_or_str(obj) {
            Some(s) => Some(s),
            None => return (false, None),
        },
    };
    let forms_str = match forms {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    match catch_unwind(AssertUnwindSafe(|| {
        sec_company_params_rs(
            t_str.as_deref(),
            c_str.as_deref(),
            f_str.as_deref(),
            forms_str.as_deref(),
        )
    })) {
        Ok(Ok(map)) => (true, Some(map)),
        _ => (false, None),
    }
}

#[pyfunction]
#[pyo3(signature = (category, query=None, make=None, model=None, year=None, limit=None))]
fn recalls_params(
    category: &Bound<'_, PyAny>,
    query: Option<&Bound<'_, PyAny>>,
    make: Option<&Bound<'_, PyAny>>,
    model: Option<&Bound<'_, PyAny>>,
    year: Option<&Bound<'_, PyAny>>,
    limit: Option<&Bound<'_, PyAny>>,
) -> (bool, Option<HashMap<String, String>>) {
    let cat_str = match category.extract::<String>() {
        Ok(s) => s,
        Err(_) => return (false, None),
    };
    let q_str = match query {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    let make_str = match make {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    let model_str = match model {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    let year_str = match year {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match extract_int_or_str(obj) {
            Some(s) => Some(s),
            None => return (false, None),
        },
    };
    let limit_str = match limit {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match extract_int_or_str(obj) {
            Some(s) => Some(s),
            None => return (false, None),
        },
    };
    match catch_unwind(AssertUnwindSafe(|| {
        recalls_params_rs(
            &cat_str,
            q_str.as_deref(),
            make_str.as_deref(),
            model_str.as_deref(),
            year_str.as_deref(),
            limit_str.as_deref(),
        )
    })) {
        Ok(Ok(map)) => (true, Some(map)),
        _ => (false, None),
    }
}

#[pyfunction]
#[pyo3(signature = (ecosystem, name, version=None))]
fn package_check_params(
    ecosystem: &Bound<'_, PyAny>,
    name: &Bound<'_, PyAny>,
    version: Option<&Bound<'_, PyAny>>,
) -> (bool, Option<HashMap<String, String>>) {
    let eco_str = match ecosystem.extract::<String>() {
        Ok(s) => s,
        Err(_) => return (false, None),
    };
    let name_str = match name.extract::<String>() {
        Ok(s) => s,
        Err(_) => return (false, None),
    };
    let ver_str = match version {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    match catch_unwind(AssertUnwindSafe(|| {
        package_check_params_rs(&eco_str, &name_str, ver_str.as_deref())
    })) {
        Ok(Ok(map)) => (true, Some(map)),
        _ => (false, None),
    }
}

#[pyfunction]
#[pyo3(signature = (url, pages=None))]
fn pdf_extract_params(
    url: &Bound<'_, PyAny>,
    pages: Option<&Bound<'_, PyAny>>,
) -> (bool, Option<HashMap<String, String>>) {
    let url_str = match url.extract::<String>() {
        Ok(s) => s,
        Err(_) => return (false, None),
    };
    let pages_str = match pages {
        None => None,
        Some(obj) if obj.is_none() => None,
        Some(obj) => match obj.extract::<String>() {
            Ok(s) => Some(s),
            Err(_) => return (false, None),
        },
    };
    match catch_unwind(AssertUnwindSafe(|| {
        pdf_extract_params_rs(&url_str, pages_str.as_deref())
    })) {
        Ok(Ok(map)) => (true, Some(map)),
        _ => (false, None),
    }
}

#[pymodule]
fn sdk_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(domain_pattern, m)?)?;
    m.add_function(wrap_pyfunction!(recall_categories, m)?)?;
    m.add_function(wrap_pyfunction!(ecosystems, m)?)?;
    m.add_function(wrap_pyfunction!(validate_domain, m)?)?;
    m.add_function(wrap_pyfunction!(sec_company_params, m)?)?;
    m.add_function(wrap_pyfunction!(recalls_params, m)?)?;
    m.add_function(wrap_pyfunction!(package_check_params, m)?)?;
    m.add_function(wrap_pyfunction!(pdf_extract_params, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_domains() {
        let cases = [
            ("example.com", "example.com"),
            ("Example.COM", "example.com"),
            ("  mailchimp.com  ", "mailchimp.com"),
            ("example.com.", "example.com"),
            ("sub.example.co.uk", "sub.example.co.uk"),
            ("xn--bcher-kva.example", "xn--bcher-kva.example"),
            ("example.xn--p1ai", "example.xn--p1ai"),
            ("a-b.io", "a-b.io"),
        ];
        for (raw, expected) in cases {
            assert_eq!(validate_domain_rs(raw), Ok(expected.to_string()));
        }
    }

    #[test]
    fn invalid_domains() {
        let long_label = format!("{}.com", "a".repeat(64));
        let too_long = format!("{}com", "a".repeat(62).chars().collect::<String>());
        let five_labels = format!("{}.com", vec!["a".repeat(62); 5].join("."));
        let cases = [
            "",
            "   ",
            "example",
            "https://example.com",
            "example.com/path",
            "example.com:443",
            "user@example.com",
            "127.0.0.1",
            "127.1",
            "0x7f.1",
            "localhost",
            "printer.local",
            "db.internal",
            "-bad.com",
            "bad-.com",
            "exa mple.com",
            "example.c0m",
            long_label.as_str(),
            five_labels.as_str(),
            "example..com",
            "[::1]",
        ];
        let _ = too_long;
        for raw in cases {
            assert!(validate_domain_rs(raw).is_err(), "expected err for {raw}");
        }
    }

    #[test]
    fn sec_company_cases() {
        let ok = sec_company_params_rs(Some("AAPL"), None, Some("5"), Some("10-K,8-K"));
        assert!(ok.is_ok());
        let map = ok.unwrap();
        assert_eq!(map.get("ticker").map(String::as_str), Some("AAPL"));
        assert_eq!(map.get("filings").map(String::as_str), Some("5"));
        assert_eq!(map.get("forms").map(String::as_str), Some("10-K,8-K"));
        assert!(sec_company_params_rs(None, None, None, None).is_err());
        assert!(sec_company_params_rs(Some("AAPL"), Some("320193"), None, None).is_err());
        assert!(sec_company_params_rs(Some("AAPL inc"), None, None, None).is_err());
        assert!(sec_company_params_rs(None, Some("12a"), None, None).is_err());
        assert!(sec_company_params_rs(Some("AAPL"), None, Some("26"), None).is_err());
    }

    #[test]
    fn recalls_cases() {
        let ok = recalls_params_rs("consumer", Some("stroller"), None, None, None, Some("3"));
        assert!(ok.is_ok());
        let veh = recalls_params_rs("vehicle", None, Some("honda"), Some("civic"), Some("2020"), None);
        assert!(veh.is_ok());
        assert!(recalls_params_rs("toys", Some("lego"), None, None, None, None).is_err());
        assert!(recalls_params_rs("consumer", None, None, None, None, None).is_err());
        assert!(recalls_params_rs("consumer", Some("x"), None, None, None, None).is_err());
        assert!(recalls_params_rs("consumer", Some("stroller"), Some("honda"), None, None, None).is_err());
        assert!(recalls_params_rs("vehicle", Some("civic"), None, None, None, None).is_err());
        assert!(recalls_params_rs("vehicle", None, Some("honda"), Some("civic"), Some("20"), None).is_err());
        assert!(recalls_params_rs("food", Some("flour"), None, None, None, Some("0")).is_err());
    }

    #[test]
    fn package_and_pdf_cases() {
        let pkg = package_check_params_rs("NPM", "@types/node", None);
        assert!(pkg.is_ok());
        assert_eq!(pkg.unwrap().get("ecosystem").map(String::as_str), Some("npm"));
        assert!(package_check_params_rs("pip", "requests", None).is_err());
        assert!(package_check_params_rs("pypi", "", None).is_err());

        let pdf = pdf_extract_params_rs("https://www.irs.gov/pub/irs-pdf/fw9.pdf", Some("1-2, 4"));
        assert!(pdf.is_ok());
        assert_eq!(pdf.unwrap().get("pages").map(String::as_str), Some("1-2,4"));

        let bad_urls = [
            "ftp://example.com/a.pdf",
            "http://127.0.0.1/a.pdf",
            "http://localhost/a.pdf",
            "http://169.254.169.254/latest/meta-data",
            "http://10.0.0.60/secret.pdf",
            "http://[::1]/a.pdf",
            "http://printer.local/a.pdf",
            "https://user:pass@example.com/a.pdf",
        ];
        for bad in bad_urls {
            assert!(pdf_extract_params_rs(bad, None).is_err(), "expected err for {bad}");
        }
        assert!(pdf_extract_params_rs("https://example.com/a.pdf", Some("one")).is_err());
    }
}
