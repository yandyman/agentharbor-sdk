# Shadow-Adapter Blueprint (Default Off)

This blueprint defines how optional Rust validation helpers can be shadowed alongside the Python SDK without changing runtime defaults or introducing failure modes.

## Feature Flag Contract

- Environment variable: `AGENTHARBOR_RS_SDK_SHADOW`
- Default value: `"0"` (disabled)
- Truthy values (case-insensitive, trimmed): `"1"`, `"true"`, `"yes"`, `"on"`
- Everything else (`None`, `""`, `"0"`, `"false"`, `"no"`, `"off"`, unknown strings): disabled (fail-closed)

## Fail-Closed `(handled, value)` Semantics

Every PyO3 boundary function returns `(handled, value)`:

1. When `handled` is `False`, the caller treats the native helper as declined and relies solely on the authoritative Python implementation.
2. Any panic inside Rust is caught by `std::panic::catch_unwind` and mapped to `(False, fallback)` instead of aborting or corrupting Python state.
3. No production code path uses `unwrap()`, `expect()`, or `panic!()`.

## Shadow Evaluation Sequence

1. Check `parse_shadow_mode(os.getenv("AGENTHARBOR_RS_SDK_SHADOW"))`.
2. When disabled, return `("skip", "shadow_disabled")` immediately with zero native validation overhead.
3. Execute the existing Python validator as the authoritative source of truth and record `(py_ok, py_value)`.
4. Invoke the native validator in shadow mode and capture `(rs_handled, rs_ok, rs_value)`.
5. Pass both outcomes to `compare_domain_shadow` or `compare_params_shadow`:
   - `match`: Python and Rust agreed on acceptance/rejection and normalized output.
   - `mismatch`: divergence detected; return Python's result and record a non-blocking diagnostic event.
   - `declined`: native call declined (`rs_handled == False`); return Python's result.

## Cross-SDK Parity Vectors

`crates/sdk_wave2_core/src/corpus.rs` emits deterministic seeded vectors for both `python/src/agentharbor/domain.py` and `js/src/domain.js`, plus parameter-validation edge cases mirroring `python/src/agentharbor/params.py`.

## Rollout Gates

1. **Stage 0 (Current)**: Crate and offline parity suite only; flag defaults to `"0"`.
2. **Stage 1 (Shadow)**: Run `corpus` stress suite and `bench` referee in CI with `PARITY_REQUIRE_WHEELS=1`; require zero `mismatch` outcomes and `pass` latency verdict.
3. **Stage 2 (Opt-In Canary)**: Explicit caller opt-in only; Python fallback remains active on any `declined` or error signal.
4. **Stage 3 (Default Consideration)**: Requires maintainer approval after clean Stage 1 and Stage 2 runs.
