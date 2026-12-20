//! Pure mirror of `python/src/agentharbor/errors.py` class hierarchy and `charged` semantics.
//!
//! Zero network, zero auth, zero panics.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorSpec {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub charged: Option<bool>,
}

pub const ERROR_SPECS: &[ErrorSpec] = &[
    ErrorSpec {
        name: "AgentHarborError",
        parent: None,
        charged: Some(false),
    },
    ErrorSpec {
        name: "InvalidInput",
        parent: Some("AgentHarborError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "InvalidDomain",
        parent: Some("InvalidInput"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "PaymentRefused",
        parent: Some("AgentHarborError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "PriceTooHigh",
        parent: Some("PaymentRefused"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "UnexpectedPayee",
        parent: Some("PaymentRefused"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "UnsupportedNetwork",
        parent: Some("PaymentRefused"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "MalformedPaymentRequired",
        parent: Some("PaymentRefused"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "WalletRequired",
        parent: Some("AgentHarborError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "PaymentFailed",
        parent: Some("AgentHarborError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "RequestFailed",
        parent: Some("AgentHarborError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "APIError",
        parent: Some("AgentHarborError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "NotCharged",
        parent: Some("APIError"),
        charged: Some(false),
    },
    ErrorSpec {
        name: "OutcomeUnknown",
        parent: Some("AgentHarborError"),
        charged: None,
    },
];

fn find_spec(name: &str) -> Option<&'static ErrorSpec> {
    ERROR_SPECS.iter().find(|s| s.name == name)
}

pub fn is_known_error_type(err_type: &str) -> bool {
    find_spec(err_type).is_some()
}

pub fn all_error_types() -> Vec<String> {
    ERROR_SPECS.iter().map(|s| s.name.to_string()).collect()
}

/// Returns `(handled, charged)` where `handled=false` declines unknown class names.
pub fn error_charged_status(err_type: &str) -> (bool, Option<bool>) {
    match find_spec(err_type) {
        Some(spec) => (true, spec.charged),
        None => (false, None),
    }
}

/// Returns `(handled, parent_name)` where `handled=false` declines unknown class names.
pub fn error_parent(err_type: &str) -> (bool, Option<String>) {
    match find_spec(err_type) {
        Some(spec) => (true, spec.parent.map(|p| p.to_string())),
        None => (false, None),
    }
}

/// Returns `(handled, is_subclass)` bounded by table length to prevent cycles.
pub fn is_subclass_of(err_type: &str, base_type: &str) -> (bool, bool) {
    let mut current = match find_spec(err_type) {
        Some(spec) => spec,
        None => return (false, false),
    };
    if find_spec(base_type).is_none() {
        return (false, false);
    }
    for _ in 0..ERROR_SPECS.len() {
        if current.name == base_type {
            return (true, true);
        }
        match current.parent.and_then(find_spec) {
            Some(parent_spec) => current = parent_spec,
            None => return (true, false),
        }
    }
    (false, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_hierarchy_and_charged() {
        assert_eq!(ERROR_SPECS.len(), 14);
        assert_eq!(error_charged_status("OutcomeUnknown"), (true, None));
        assert_eq!(error_charged_status("NotCharged"), (true, Some(false)));
        assert_eq!(error_charged_status("NoSuchError"), (false, None));
        assert_eq!(is_subclass_of("PriceTooHigh", "PaymentRefused"), (true, true));
        assert_eq!(is_subclass_of("PriceTooHigh", "AgentHarborError"), (true, true));
        assert_eq!(is_subclass_of("InvalidDomain", "InvalidInput"), (true, true));
        assert_eq!(is_subclass_of("NotCharged", "APIError"), (true, true));
        assert_eq!(is_subclass_of("NotCharged", "PaymentRefused"), (true, false));
        assert_eq!(is_subclass_of("OutcomeUnknown", "NoSuchError"), (false, false));
    }
}
