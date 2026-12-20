# sdk_wave2_core

Standalone pure-Rust PyO3 crate (`pyo3 = "0.30"`, `abi3-py310`, `#![forbid(unsafe_code)]`) providing Wave 2 validation infrastructure for `yandyman/agentharbor-sdk`.

All pure non-network, non-auth, non-billing Python helpers in `python/src/agentharbor/` (`domain.py` and `params.py`) are already covered by Wave 1 PR #15 (`crates/sdk_core/`). This crate is strictly non-overlapping and leaves existing SDK runtime defaults untouched.

## Modules

- `corpus`: deterministic `Xorshift64` stress/fuzz corpus generators for domain and query-parameter validation, plus a 64-bit FNV-1a corpus fingerprint.
- `shadow`: default-off (`AGENTHARBOR_RS_SDK_SHADOW=0`) shadow-adapter decision helpers implementing fail-closed `(handled, value)` decline semantics.
- `bench`: deterministic latency sample summarizer (`min`, `p50`, `p95`, `max`, `mean`) and regression referee (`pass`, `warn`, `fail`, `invalid`).
- `lib`: PyO3 bindings wrapping every exported entry point in `std::panic::catch_unwind` with zero `unwrap`, `expect`, or `panic!` outside `#[cfg(test)]`.

## Build and Test

```bash
# Rust unit tests
cargo test --manifest-path crates/sdk_wave2_core/Cargo.toml

# Build Python wheel (requires Rust + maturin)
maturin develop --manifest-path crates/sdk_wave2_core/Cargo.toml

# Offline parity & static checks
python3 -m unittest crates/sdk_wave2_core/py_tests/test_sdk_wave2_core_parity.py

# Strict wheel-required parity gate
PARITY_REQUIRE_WHEELS=1 python3 -m unittest crates/sdk_wave2_core/py_tests/test_sdk_wave2_core_parity.py
```

## Public Safety and Scope

- Zero network, auth, credential, wallet, or billing logic.
- Zero runtime dependencies beyond `std` and `pyo3`.
- Does not alter `python/` or `js/` default execution paths.
