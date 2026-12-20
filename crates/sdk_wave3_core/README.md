# sdk_wave3_core

Standalone pure-Rust PyO3 crate for `agentharbor` SDK Wave 3.

## Scope (non-overlapping with PR #15 and PR #16)

- Wave 1 PR `#15` (`crates/sdk_core/`): mirrors `domain.py` and `params.py`.
- Wave 2 PR `#16` (`crates/sdk_wave2_core/`): deterministic stress corpus, default-off shadow blueprint, and benchmark referee.
- Wave 3 (`crates/sdk_wave3_core/`): mirrors pure helpers from:
  - `python/src/agentharbor/_tools.py` (tool catalog constants, lookup helpers, USD price syntax validator)
  - `python/src/agentharbor/errors.py` (14-class error hierarchy and `charged` status metadata)
  - `python/src/agentharbor/langchain.py` (`format_error` and `select_tool_names` pure helpers)

Existing Python SDK modules and defaults are untouched. No network, auth, or payment-signing logic is included.

## Guarantees

- `#![forbid(unsafe_code)]`
- `pyo3 = "0.30"` with `abi3-py310`
- Zero `unwrap`, `expect`, `panic!`, `todo!`, or `unimplemented!` outside `#[cfg(test)]`
- All Python exports wrapped in `std::panic::catch_unwind` returning `(handled, value)` fail-closed decline semantics

## Build and Verify

```bash
# Rust unit tests (requires Rust toolchain)
cargo test --manifest-path crates/sdk_wave3_core/Cargo.toml

# Build and install Python wheel (requires maturin)
maturin develop --manifest-path crates/sdk_wave3_core/Cargo.toml --release

# Offline reference + static checks (no wheel required)
python3 -m unittest crates/sdk_wave3_core/py_tests/test_sdk_wave3_core_parity.py

# Strict wheel parity gate (fails if wheel is absent)
PARITY_REQUIRE_WHEELS=1 python3 -m unittest crates/sdk_wave3_core/py_tests/test_sdk_wave3_core_parity.py
```
