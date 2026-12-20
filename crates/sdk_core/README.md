# sdk_core

Standalone pure-Rust PyO3 crate mirroring the pure, zero-network input validation helpers in
`python/src/agentharbor/domain.py` and `python/src/agentharbor/params.py`.

## Design

- `#![forbid(unsafe_code)]`
- `pyo3 = "0.30"` with `abi3-py310`
- Zero additional Rust crate dependencies (standard library only, zero network I/O, zero auth or billing logic)
- Fail-closed `(handled, value)` return semantics wrapped in `std::panic::catch_unwind`
  - `(true, result)` when the input is valid and normalized in Rust
  - `(false, None)` when the input is invalid, unsupported, or outside the Rust fast-path, so callers fall back to the Python reference implementation
- Zero `.unwrap()`, `.expect()`, or `panic!` outside `#[cfg(test)]`
- Existing SDK runtime defaults are unchanged.

## Exported Functions

- `domain_pattern() -> (bool, str)`
- `validate_domain(value: object) -> (bool, str | None)`
- `recall_categories() -> (bool, list[str])`
- `ecosystems() -> (bool, list[str])`
- `sec_company_params(ticker=None, cik=None, filings=None, forms=None) -> (bool, dict[str, str] | None)`
- `recalls_params(category, query=None, make=None, model=None, year=None, limit=None) -> (bool, dict[str, str] | None)`
- `package_check_params(ecosystem, name, version=None) -> (bool, dict[str, str] | None)`
- `pdf_extract_params(url, pages=None) -> (bool, dict[str, str] | None)`

## Verification

Run the offline parity suite (reference contract tests run without a wheel; set
`PARITY_REQUIRE_WHEELS=1` to require the compiled `sdk_core` wheel):

```bash
python3 -m unittest crates/sdk_core/py_tests/test_sdk_core_parity.py
```

Note: `cargo` and `rustc` were not available in the authoring sandbox, so Rust compilation,
`cargo test`, and wheel parity execution with `PARITY_REQUIRE_WHEELS=1` remain pending in an
environment with a Rust toolchain.
