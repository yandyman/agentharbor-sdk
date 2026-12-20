# Rust Wheel CI Verification Blueprint

This document is a **design-only blueprint** for building and verifying optional `abi3-py310` Rust wheels for `agentharbor-sdk` once Wave 1 (`#15`), Wave 2 (`#16`), and Wave 3 (`#17`) crates are ready for toolchain execution. It intentionally makes zero edits to `.github/` workflow files.

## Proposed Build Matrix

Because all three crates target `pyo3 = "0.30"` with `abi3-py310`, one wheel per OS and CPU architecture covers Python 3.10 and newer:

| Target | OS Runner | Architecture | Artifact Format |
| --- | --- | --- | --- |
| Linux x64 | `ubuntu-latest` | `x86_64` | `manylinux` wheel (`abi3`) |
| Linux arm64 | `ubuntu-24.04-arm` (or QEMU) | `aarch64` | `manylinux` wheel (`abi3`) |
| macOS arm64 | `macos-latest` | `arm64` | macOS wheel (`abi3`) |
| Windows x64 | `windows-latest` | `x86_64` | Windows wheel (`abi3`) |

## Per-Crate CI Verification Steps

Run the following stages for each crate (`sdk_core`, `sdk_wave2_core`, `sdk_wave3_core`):

1. **Static safety check**
   - Confirm `#![forbid(unsafe_code)]` is present at the crate root.
   - Confirm zero `unwrap()`, `expect()`, or `panic!` calls outside `#[cfg(test)]`.
   - Confirm zero network, HTTP, auth, or payment-signing dependencies in `Cargo.toml`.
2. **Rust checks**
   - `cargo fmt --check --manifest-path crates/<crate>/Cargo.toml`
   - `cargo clippy --manifest-path crates/<crate>/Cargo.toml --all-targets -- -D warnings`
   - `cargo test --manifest-path crates/<crate>/Cargo.toml`
3. **Wheel build**
   - `maturin build --release --manifest-path crates/<crate>/Cargo.toml --out dist/`
   - Verify wheel metadata declares `cp310-abi3` (or matching `abi3` tag).
4. **Strict Python parity gate**
   - Install the freshly built wheel into a clean Python 3.10+ virtual environment.
   - Run `PARITY_REQUIRE_WHEELS=1 python3 -m unittest discover -s crates/<crate>/py_tests -p "test_*.py" -v`.
   - Require exit code `0` with zero skipped wheel-parity tests.
5. **Pure-Python regression check**
   - In a separate virtual environment with **no** Rust wheels installed, verify the SDK still imports cleanly and existing Python tests pass with `AGENTHARBOR_RS_SDK_SHADOW=0`.

## Security and Public-Repo Checklist

- [ ] No secrets, API keys, `.env` files, or credentials referenced in workflow inputs or test fixtures.
- [ ] Pin third-party GitHub Actions to full commit SHAs before enabling automated wheel builds.
- [ ] Keep CI permissions least-privilege (`contents: read` for build/test jobs; separate release job for publishing).
- [ ] Confirm `cargo audit` or `cargo deny` shows no unreviewed vulnerabilities if added later.
- [ ] Confirm wheel artifacts contain only the compiled extension module and expected license/metadata files.

## Release and Rollback Criteria

- **Promotion gate:** Promote a crate from Draft WIP to optional wheel release only after all 5 verification steps pass on at least Linux `x86_64` and macOS `arm64`, with parity tests green under `PARITY_REQUIRE_WHEELS=1`.
- **Default-off rollout:** Keep `AGENTHARBOR_RS_SDK_SHADOW=0` as the default in all published releases until shadow telemetry or maintainer review confirms zero behavioral drift.
- **Instant rollback:** Because Python remains the authoritative path and Rust helpers fail closed with `(handled, value)`, disabling `AGENTHARBOR_RS_SDK_SHADOW` or uninstalling the wheel reverts behavior immediately without code changes.

## Maintenance Cadence

When updating any mirrored Python module (`domain.py`, `params.py`, `_tools.py`, `errors.py`, or `langchain.py`), run all three parity suites with `PARITY_REQUIRE_WHEELS=1` before merging so Rust and Python contracts stay synchronized.
