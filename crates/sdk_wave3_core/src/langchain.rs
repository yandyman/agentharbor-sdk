//! Pure helpers mirroring `python/src/agentharbor/langchain.py`.
//!
//! Excludes asyncio runtime bridging, pydantic schema creation, and client calls.
//! Zero network, zero auth, zero panics.

use crate::tools::TOOL_SPECS;

/// Formats an error message identically to `agentharbor.langchain.format_error`.
///
/// Declines empty or control-character error class names with `(false, "")`.
pub fn format_error(err_type: &str, message: &str, charged: Option<bool>) -> (bool, String) {
    if err_type.is_empty()
        || err_type
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return (false, String::new());
    }
    let label = match charged {
        Some(false) => "not charged",
        None => "charge status unknown",
        Some(true) => "charged",
    };
    (true, format!("{err_type} ({label}): {message}"))
}

/// Filters `TOOL_SPECS` using the same rule as `agentharbor.langchain.get_tools`.
///
/// When `include` is `None`, all tool names are returned in catalog order.
/// When `include` is `Some(items)`, a tool is kept if its `name` or `method` is present.
pub fn select_tool_names(include: Option<&[String]>) -> (bool, Vec<String>) {
    let selected = match include {
        None => TOOL_SPECS.iter().map(|s| s.name.to_string()).collect(),
        Some(items) => TOOL_SPECS
            .iter()
            .filter(|s| {
                items
                    .iter()
                    .any(|item| item == s.name || item == s.method)
            })
            .map(|s| s.name.to_string())
            .collect(),
    };
    (true, selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_error_matches_python() {
        assert_eq!(
            format_error("InvalidDomain", "bad host", Some(false)),
            (true, "InvalidDomain (not charged): bad host".to_string())
        );
        assert_eq!(
            format_error("OutcomeUnknown", "timeout", None),
            (
                true,
                "OutcomeUnknown (charge status unknown): timeout".to_string()
            )
        );
        assert_eq!(
            format_error("APIError", "boom", Some(true)),
            (true, "APIError (charged): boom".to_string())
        );
        assert_eq!(format_error("", "msg", Some(false)), (false, String::new()));
    }

    #[test]
    fn select_tool_names_preserves_order() {
        let (_, all) = select_tool_names(None);
        assert_eq!(all.len(), 6);
        let filter = vec!["audit".to_string(), "agentharbor_company".to_string()];
        let (_, subset) = select_tool_names(Some(&filter));
        assert_eq!(
            subset,
            vec![
                "agentharbor_company".to_string(),
                "agentharbor_audit".to_string()
            ]
        );
    }
}
