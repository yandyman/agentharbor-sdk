//! Deterministic stress/fuzz corpus generators and FNV-1a fingerprinting.

pub const MAX_CORPUS_SIZE: usize = 10_000;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

const VALID_DOMAINS: &[&str] = &[
    "example.com",
    "sub.example.com",
    "a.b.c.example.org",
    "xn--d1acufc.xn--p1ai",
    "company-1.co.uk",
    "my-site.io",
];

const BLOCKED_TLDS: &[&str] = &[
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

const VALID_TLDS: &[&str] = &["com", "org", "net", "io", "dev", "example"];

const RECALL_CATEGORIES: &[&str] = &["consumer", "vehicle", "food", "drug", "device"];

const ECOSYSTEMS: &[&str] = &["pypi", "npm", "go", "cargo", "maven", "nuget", "rubygems"];

/// Deterministic Xorshift64 PRNG with zero global state.
#[derive(Clone, Debug)]
pub struct Xorshift64 {
    state: u64,
}

impl Xorshift64 {
    pub fn new(seed: u64) -> Self {
        let initial = if seed == 0 { 0x9e3779b97f4a7c15 } else { seed };
        Self { state: initial }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn pick_index(&mut self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        (self.next_u64() as usize) % len
    }
}

/// Deterministic 64-bit FNV-1a fingerprint over a sequence of strings.
pub fn corpus_fingerprint(items: &[String]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for item in items {
        for &b in item.as_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn repeat_char(ch: char, n: usize) -> String {
    let mut out = String::with_capacity(n);
    for _ in 0..n {
        out.push(ch);
    }
    out
}

/// Curated canonical domain vectors matching `python/src/agentharbor/domain.py`
/// and `js/src/domain.js`.
pub fn canonical_domain_vectors() -> Vec<(String, String, bool)> {
    let label_63 = repeat_char('a', 63);
    let label_64 = repeat_char('a', 64);
    let max_253 = format!(
        "{}.{}.{}.{}.com",
        repeat_char('a', 63),
        repeat_char('b', 63),
        repeat_char('c', 63),
        repeat_char('d', 57)
    );
    let over_254 = format!(
        "{}.{}.{}.{}.com",
        repeat_char('a', 63),
        repeat_char('b', 63),
        repeat_char('c', 63),
        repeat_char('d', 58)
    );

    vec![
        ("valid_basic".to_string(), "example.com".to_string(), true),
        (
            "valid_upper_ws_dot".to_string(),
            "  EXAMPLE.COM.  ".to_string(),
            true,
        ),
        (
            "valid_subdomain".to_string(),
            "api.v2.example.org".to_string(),
            true,
        ),
        (
            "valid_punycode_tld".to_string(),
            "site.xn--p1ai".to_string(),
            true,
        ),
        (
            "valid_hyphen_interior".to_string(),
            "my-company-1.co.uk".to_string(),
            true,
        ),
        (
            "valid_label_63".to_string(),
            format!("{label_63}.com"),
            true,
        ),
        ("valid_max_253".to_string(), max_253, true),
        ("reject_empty".to_string(), String::new(), false),
        ("reject_whitespace_only".to_string(), "   ".to_string(), false),
        ("reject_single_label".to_string(), "example".to_string(), false),
        (
            "reject_trailing_dot_only".to_string(),
            ".".to_string(),
            false,
        ),
        (
            "reject_double_dot".to_string(),
            "a..example.com".to_string(),
            false,
        ),
        (
            "reject_leading_hyphen".to_string(),
            "-example.com".to_string(),
            false,
        ),
        (
            "reject_trailing_hyphen".to_string(),
            "example-.com".to_string(),
            false,
        ),
        (
            "reject_label_64".to_string(),
            format!("{label_64}.com"),
            false,
        ),
        ("reject_over_254".to_string(), over_254, false),
        (
            "reject_scheme".to_string(),
            "https://example.com".to_string(),
            false,
        ),
        (
            "reject_port".to_string(),
            "example.com:443".to_string(),
            false,
        ),
        (
            "reject_path".to_string(),
            "example.com/path".to_string(),
            false,
        ),
        (
            "reject_query".to_string(),
            "example.com?a=1".to_string(),
            false,
        ),
        (
            "reject_fragment".to_string(),
            "example.com#top".to_string(),
            false,
        ),
        (
            "reject_userinfo".to_string(),
            "user@example.com".to_string(),
            false,
        ),
        (
            "reject_percent".to_string(),
            "example%2ecom".to_string(),
            false,
        ),
        ("reject_ipv4".to_string(), "93.184.216.34".to_string(), false),
        (
            "reject_numeric_tld".to_string(),
            "example.123".to_string(),
            false,
        ),
        (
            "reject_alnum_tld".to_string(),
            "example.c0m".to_string(),
            false,
        ),
        (
            "reject_unicode".to_string(),
            "ex\u{00e4}mple.com".to_string(),
            false,
        ),
        (
            "reject_tld_localhost".to_string(),
            "app.localhost".to_string(),
            false,
        ),
        (
            "reject_tld_local".to_string(),
            "printer.local".to_string(),
            false,
        ),
        (
            "reject_tld_localdomain".to_string(),
            "box.localdomain".to_string(),
            false,
        ),
        (
            "reject_tld_internal".to_string(),
            "svc.internal".to_string(),
            false,
        ),
        (
            "reject_tld_intranet".to_string(),
            "portal.intranet".to_string(),
            false,
        ),
        ("reject_tld_lan".to_string(), "router.lan".to_string(), false),
        ("reject_tld_home".to_string(), "nas.home".to_string(), false),
        ("reject_tld_corp".to_string(), "ad.corp".to_string(), false),
        (
            "reject_tld_private".to_string(),
            "db.private".to_string(),
            false,
        ),
        (
            "reject_tld_invalid".to_string(),
            "test.invalid".to_string(),
            false,
        ),
        (
            "reject_tld_arpa".to_string(),
            "1.0.0.127.in-addr.arpa".to_string(),
            false,
        ),
        (
            "reject_tld_onion".to_string(),
            "hidden.onion".to_string(),
            false,
        ),
    ]
}

/// Generates up to `count` (capped at `MAX_CORPUS_SIZE`) deterministic domain stress vectors.
pub fn generate_domain_stress_corpus(seed: u64, count: usize) -> Vec<(String, String, bool)> {
    let target = count.min(MAX_CORPUS_SIZE);
    let mut out = canonical_domain_vectors();
    if out.len() >= target {
        out.truncate(target);
        return out;
    }

    let mut rng = Xorshift64::new(seed);
    let mut idx = 0usize;
    while out.len() < target {
        let mode = rng.next_u64() % 5;
        let entry = match mode {
            0 => {
                let d_idx = rng.pick_index(VALID_DOMAINS.len());
                let base = VALID_DOMAINS.get(d_idx).copied().unwrap_or("example.com");
                let upper = rng.next_u64() % 2 == 0;
                let dot = rng.next_u64() % 2 == 0;
                let ws = rng.next_u64() % 2 == 0;
                let mut val = if upper {
                    base.to_ascii_uppercase()
                } else {
                    base.to_string()
                };
                if dot {
                    val.push('.');
                }
                if ws {
                    val = format!(" {val} ");
                }
                (format!("fuzz_valid_{idx}"), val, true)
            }
            1 => {
                let t_idx = rng.pick_index(BLOCKED_TLDS.len());
                let tld = BLOCKED_TLDS.get(t_idx).copied().unwrap_or("local");
                (
                    format!("fuzz_blocked_tld_{idx}"),
                    format!("host-{idx}.{tld}"),
                    false,
                )
            }
            2 => {
                let t_idx = rng.pick_index(VALID_TLDS.len());
                let tld = VALID_TLDS.get(t_idx).copied().unwrap_or("com");
                let prefix_len = 1 + (rng.next_u64() as usize % 20);
                let host = repeat_char('h', prefix_len);
                (
                    format!("fuzz_synthetic_valid_{idx}"),
                    format!("{host}-{idx}.{tld}"),
                    true,
                )
            }
            3 => {
                let bad_tokens = ["https://", "http://", "/", ":", "?", "#", "@", " "];
                let b_idx = rng.pick_index(bad_tokens.len());
                let tok = bad_tokens.get(b_idx).copied().unwrap_or("/");
                let val = if tok.ends_with("://") {
                    format!("{tok}example-{idx}.com")
                } else {
                    format!("example-{idx}.com{tok}x")
                };
                (format!("fuzz_delim_{idx}"), val, false)
            }
            _ => {
                let val = format!("-bad-{idx}.com");
                (format!("fuzz_hyphen_{idx}"), val, false)
            }
        };
        out.push(entry);
        idx = idx.saturating_add(1);
    }
    out
}

/// Curated canonical parameter validation vectors mirroring `python/src/agentharbor/params.py`.
pub fn canonical_param_vectors() -> Vec<(String, String, String, bool)> {
    vec![
        (
            "sec_company".to_string(),
            "valid_ticker".to_string(),
            "AAPL".to_string(),
            true,
        ),
        (
            "sec_company".to_string(),
            "valid_ticker_dot".to_string(),
            "BRK.B".to_string(),
            true,
        ),
        (
            "sec_company".to_string(),
            "reject_ticker_long".to_string(),
            "ABCDEFGHIJK".to_string(),
            false,
        ),
        (
            "sec_company".to_string(),
            "valid_cik".to_string(),
            "0000320193".to_string(),
            true,
        ),
        (
            "sec_company".to_string(),
            "reject_cik_11".to_string(),
            "00003201931".to_string(),
            false,
        ),
        (
            "sec_company".to_string(),
            "valid_filings_max".to_string(),
            "25".to_string(),
            true,
        ),
        (
            "sec_company".to_string(),
            "reject_filings_over".to_string(),
            "26".to_string(),
            false,
        ),
        (
            "recalls".to_string(),
            "valid_category".to_string(),
            "consumer".to_string(),
            true,
        ),
        (
            "recalls".to_string(),
            "reject_category".to_string(),
            "unknown".to_string(),
            false,
        ),
        (
            "recalls".to_string(),
            "valid_year".to_string(),
            "2024".to_string(),
            true,
        ),
        (
            "recalls".to_string(),
            "reject_year_short".to_string(),
            "24".to_string(),
            false,
        ),
        (
            "package_check".to_string(),
            "valid_ecosystem".to_string(),
            "cargo".to_string(),
            true,
        ),
        (
            "package_check".to_string(),
            "reject_ecosystem".to_string(),
            "cran".to_string(),
            false,
        ),
        (
            "package_check".to_string(),
            "valid_name_214".to_string(),
            repeat_char('p', 214),
            true,
        ),
        (
            "package_check".to_string(),
            "reject_name_215".to_string(),
            repeat_char('p', 215),
            false,
        ),
        (
            "pdf_extract".to_string(),
            "valid_url".to_string(),
            "https://example.com/report.pdf".to_string(),
            true,
        ),
        (
            "pdf_extract".to_string(),
            "reject_url_localhost".to_string(),
            "http://localhost/report.pdf".to_string(),
            false,
        ),
        (
            "pdf_extract".to_string(),
            "reject_url_loopback".to_string(),
            "http://127.0.0.1/report.pdf".to_string(),
            false,
        ),
        (
            "pdf_extract".to_string(),
            "reject_url_userinfo".to_string(),
            "https://user:pass@example.com/report.pdf".to_string(),
            false,
        ),
        (
            "pdf_extract".to_string(),
            "valid_pages".to_string(),
            "1,3,5-7".to_string(),
            true,
        ),
        (
            "pdf_extract".to_string(),
            "reject_pages_open_range".to_string(),
            "1-".to_string(),
            false,
        ),
    ]
}

/// Generates up to `count` (capped at `MAX_CORPUS_SIZE`) deterministic parameter stress vectors.
pub fn generate_param_stress_corpus(seed: u64, count: usize) -> Vec<(String, String, String, bool)> {
    let target = count.min(MAX_CORPUS_SIZE);
    let mut out = canonical_param_vectors();
    if out.len() >= target {
        out.truncate(target);
        return out;
    }

    let mut rng = Xorshift64::new(seed);
    let mut idx = 0usize;
    while out.len() < target {
        let mode = rng.next_u64() % 4;
        let entry = match mode {
            0 => {
                let c_idx = rng.pick_index(RECALL_CATEGORIES.len());
                let cat = RECALL_CATEGORIES.get(c_idx).copied().unwrap_or("consumer");
                (
                    "recalls".to_string(),
                    format!("fuzz_cat_{idx}"),
                    cat.to_string(),
                    true,
                )
            }
            1 => {
                let e_idx = rng.pick_index(ECOSYSTEMS.len());
                let eco = ECOSYSTEMS.get(e_idx).copied().unwrap_or("pypi");
                (
                    "package_check".to_string(),
                    format!("fuzz_eco_{idx}"),
                    eco.to_string(),
                    true,
                )
            }
            2 => {
                let n = 1 + (rng.next_u64() % 25);
                (
                    "sec_company".to_string(),
                    format!("fuzz_filings_ok_{idx}"),
                    n.to_string(),
                    true,
                )
            }
            _ => {
                let n = 26 + (rng.next_u64() % 100);
                (
                    "sec_company".to_string(),
                    format!("fuzz_filings_bad_{idx}"),
                    n.to_string(),
                    false,
                )
            }
        };
        out.push(entry);
        idx = idx.saturating_add(1);
    }
    out
}
