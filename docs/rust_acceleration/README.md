# Rust Acceleration Overview (Public SDK)

This directory documents the optional, pure-Rust acceleration crates designed for `agentharbor-sdk` alongside the default pure-Python implementation. The pure-Python SDK remains the default runtime path; Rust wheels are strictly opt-in and never required to install or use `agentharbor-sdk`.

## Design Principles

- **Default-off safety:** Shadow comparison is controlled by `AGENTHARBOR_RS_SDK_SHADOW=0` (default off). When a compiled wheel is absent or declines a call, callers fall back cleanly to Python.
- **No `unsafe` code:** Every crate enforces `#![forbid(unsafe_code)]`.
- **Fail-closed PyO3 boundary:** Exports target `pyo3 = "0.30"` with `abi3-py310` and wrap execution in `catch_unwind`, returning explicit `(handled, value)` pairs instead of panicking across the Python boundary.
- **No `unwrap`/`expect`/`panic!` in production paths:** Those macros are excluded outside `#[cfg(test)]`.
- **Zero network or signing logic:** Crates mirror only pure validation, metadata, error-taxonomy, corpus, shadow-adapter, and benchmark helper logic. HTTP transport, authentication, and payment signing stay in Python.

## Crate and Documentation Map

| Wave | Path | Draft PR | Scope |
| --- | --- | --- | --- |
| Wave 1 | `crates/sdk_core/` | `#15` | Pure-Rust mirrors for `python/src/agentharbor/domain.py` and `python/src/agentharbor/params.py`, with parity suite in `crates/sdk_core/py_tests/test_sdk_core_parity.py`. |
| Wave 2 | `crates/sdk_wave2_core/` | `#16` | Deterministic `Xorshift64` stress/fuzz corpus and FNV-1a fingerprint (`src/corpus.rs`), default-off shadow-adapter helpers (`src/shadow.rs`), blueprint (`docs/SHADOW_ADAPTER_BLUEPRINT.md`), and benchmark referee (`src/bench.rs`), with parity suite in `crates/sdk_wave2_core/py_tests/test_sdk_wave2_core_parity.py`. |
| Wave 3 | `crates/sdk_wave3_core/` | `#17` | Pure-Rust mirrors for `python/src/agentharbor/_tools.py` (6 tool specs, `DOMAIN_DESCRIPTION`, price syntax validation), `python/src/agentharbor/errors.py` (14-class hierarchy and `charged` flags), and `python/src/agentharbor/langchain.py` (`format_error`, `select_tool_names`), with parity suite in `crates/sdk_wave3_core/py_tests/test_sdk_wave3_core_parity.py`. |
| Wave 4 | `docs/rust_acceleration/` | Current PR | Public-safe overview, quickstart examples, and design-only wheel CI verification blueprint. Zero changes to Python runtime modules, Rust crates, or `.github/` workflows. |

## Reading Guide

- [QUICKSTART.md](QUICKSTART.md): Local prerequisites, optional wheel builds, parity test commands, and safe runtime probing snippets.
- [WHEEL_CI_BLUEPRINT.md](WHEEL_CI_BLUEPRINT.md): Design-only CI matrix, verification checklist, and rollout/rollback criteria for publishing and gating `abi3-py310` wheels.

## Scope and Compatibility Notes

- All three crates in Waves 1 through 3 remain in Draft WIP status until compiled and verified in a CI environment with `cargo`, `rustc`, and `maturin`.
- Installing `agentharbor-sdk` without Rust wheels continues to work identically on Python 3.10+.
- Nothing in this directory modifies existing Python runtime defaults, JavaScript clients (`js/`), MCP code (`mcp/`), or CI workflow files (`.github/`).
