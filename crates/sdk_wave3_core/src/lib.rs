#![forbid(unsafe_code)]

//! Standalone pure-Rust PyO3 crate for `agentharbor` SDK Wave 3.
//!
//! Mirrors pure metadata, error taxonomy, and LangChain formatting helpers from:
//! - `python/src/agentharbor/_tools.py`
//! - `python/src/agentharbor/errors.py`
//! - `python/src/agentharbor/langchain.py`
//!
//! Every Python-facing export uses `catch_unwind` with `(handled, value)`
//! fail-closed decline semantics.

pub mod errors;
pub mod langchain;
pub mod tools;

use pyo3::prelude::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn guard<T: Default>(f: impl FnOnce() -> (bool, T)) -> (bool, T) {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| (false, T::default()))
}

#[pyfunction]
fn domain_description() -> (bool, String) {
    guard(|| (true, tools::DOMAIN_DESCRIPTION.to_string()))
}

#[pyfunction]
fn price_for_path(path: &str) -> (bool, Option<String>) {
    guard(|| tools::price_for_path(path))
}

#[pyfunction]
fn tool_spec_by_name(name: &str) -> (bool, Option<tools::ToolSpecTuple>) {
    guard(|| tools::tool_spec_by_name(name))
}

#[pyfunction]
fn tool_spec_by_method(method: &str) -> (bool, Option<tools::ToolSpecTuple>) {
    guard(|| tools::tool_spec_by_method(method))
}

#[pyfunction]
fn tool_spec_by_path(path: &str) -> (bool, Option<tools::ToolSpecTuple>) {
    guard(|| tools::tool_spec_by_path(path))
}

#[pyfunction]
fn all_tool_names() -> (bool, Vec<String>) {
    guard(|| (true, tools::all_tool_names()))
}

#[pyfunction]
fn all_tool_methods() -> (bool, Vec<String>) {
    guard(|| (true, tools::all_tool_methods()))
}

#[pyfunction]
fn all_tool_paths() -> (bool, Vec<String>) {
    guard(|| (true, tools::all_tool_paths()))
}

#[pyfunction]
fn validate_price_usd(price: &str) -> (bool, bool) {
    guard(|| tools::validate_price_usd(price))
}

#[pyfunction]
fn is_known_error_type(err_type: &str) -> (bool, bool) {
    guard(|| (true, errors::is_known_error_type(err_type)))
}

#[pyfunction]
fn all_error_types() -> (bool, Vec<String>) {
    guard(|| (true, errors::all_error_types()))
}

#[pyfunction]
fn error_charged_status(err_type: &str) -> (bool, Option<bool>) {
    guard(|| errors::error_charged_status(err_type))
}

#[pyfunction]
fn error_parent(err_type: &str) -> (bool, Option<String>) {
    guard(|| errors::error_parent(err_type))
}

#[pyfunction]
fn is_subclass_of(err_type: &str, base_type: &str) -> (bool, bool) {
    guard(|| errors::is_subclass_of(err_type, base_type))
}

#[pyfunction]
#[pyo3(signature = (err_type, message, charged=None))]
fn format_error(err_type: &str, message: &str, charged: Option<bool>) -> (bool, String) {
    guard(|| langchain::format_error(err_type, message, charged))
}

#[pyfunction]
#[pyo3(signature = (include=None))]
fn select_tool_names(include: Option<Vec<String>>) -> (bool, Vec<String>) {
    guard(|| langchain::select_tool_names(include.as_deref()))
}

#[pymodule]
fn sdk_wave3_core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(domain_description, m)?)?;
    m.add_function(wrap_pyfunction!(price_for_path, m)?)?;
    m.add_function(wrap_pyfunction!(tool_spec_by_name, m)?)?;
    m.add_function(wrap_pyfunction!(tool_spec_by_method, m)?)?;
    m.add_function(wrap_pyfunction!(tool_spec_by_path, m)?)?;
    m.add_function(wrap_pyfunction!(all_tool_names, m)?)?;
    m.add_function(wrap_pyfunction!(all_tool_methods, m)?)?;
    m.add_function(wrap_pyfunction!(all_tool_paths, m)?)?;
    m.add_function(wrap_pyfunction!(validate_price_usd, m)?)?;
    m.add_function(wrap_pyfunction!(is_known_error_type, m)?)?;
    m.add_function(wrap_pyfunction!(all_error_types, m)?)?;
    m.add_function(wrap_pyfunction!(error_charged_status, m)?)?;
    m.add_function(wrap_pyfunction!(error_parent, m)?)?;
    m.add_function(wrap_pyfunction!(is_subclass_of, m)?)?;
    m.add_function(wrap_pyfunction!(format_error, m)?)?;
    m.add_function(wrap_pyfunction!(select_tool_names, m)?)?;
    Ok(())
}
