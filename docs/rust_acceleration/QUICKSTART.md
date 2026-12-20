# Rust Acceleration Quickstart

This guide shows how to build the optional `agentharbor-sdk` Rust crates locally, run their Python parity suites, and probe wheel availability safely without breaking pure-Python installs.

## Prerequisites

- **Python 3.10+** (crates target `abi3-py310` via `pyo3 = "0.30"`).
- **Pure-Python use only:** No Rust toolchain is required if you are not compiling the optional crates.
- **Optional wheel builds:** Install a stable Rust toolchain (`rustc` and `cargo`) and `maturin` inside your virtual environment:

```bash
python3 -m pip install --upgrade pip maturin
```

## Building Optional Crates Locally

Once Waves 1 through 3 are available on your checkout, build each crate in release mode or develop mode from the repository root:

```bash
# Wave 1: domain and parameter validation
maturin develop --release --manifest-path crates/sdk_core/Cargo.toml

# Wave 2: stress corpus, shadow helpers, and benchmark referee
maturin develop --release --manifest-path crates/sdk_wave2_core/Cargo.toml

# Wave 3: tool metadata, error taxonomy, and LangChain helper logic
maturin develop --release --manifest-path crates/sdk_wave3_core/Cargo.toml
```

To build standalone wheels without installing them into the active environment, replace `maturin develop` with `maturin build --release --out dist/`.

## Running Parity Suites

Each crate includes a standalone `unittest` parity suite using `importlib`. Without compiled wheels, pure-Python reference and static checks still run while wheel-dependent parity tests are skipped:

```bash
# Reference and static checks (wheels optional)
python3 -m unittest discover -s crates/sdk_core/py_tests -p "test_*.py" -v
python3 -m unittest discover -s crates/sdk_wave2_core/py_tests -p "test_*.py" -v
python3 -m unittest discover -s crates/sdk_wave3_core/py_tests -p "test_*.py" -v
```

To enforce strict wheel presence (recommended in CI once wheels are built), set `PARITY_REQUIRE_WHEELS=1`:

```bash
PARITY_REQUIRE_WHEELS=1 python3 -m unittest discover -s crates/sdk_core/py_tests -p "test_*.py" -v
PARITY_REQUIRE_WHEELS=1 python3 -m unittest discover -s crates/sdk_wave2_core/py_tests -p "test_*.py" -v
PARITY_REQUIRE_WHEELS=1 python3 -m unittest discover -s crates/sdk_wave3_core/py_tests -p "test_*.py" -v
```

When compiled wheels are missing, `PARITY_REQUIRE_WHEELS=1` intentionally exits non-zero so CI cannot silently skip parity verification.

## Shadow Mode Flag

Shadow comparison is off by default:

```bash
# Default behavior: pure-Python path only
export AGENTHARBOR_RS_SDK_SHADOW=0

# Opt-in shadow verification when Wave 2 wheels are installed
export AGENTHARBOR_RS_SDK_SHADOW=1
```

## Probing Optional Wheels Safely in Python

Callers integrating with optional crates should import via `importlib.util.find_spec` or handle `ImportError`, and treat any `(False, ...)` tuple from a fail-closed Rust helper as a signal to run the Python implementation:

```python
import importlib
import os
from typing import Any, Callable, Optional


def load_optional_module(module_name: str) -> Optional[Any]:
    """Return an optional compiled module if installed, else None."""
    try:
        return importlib.import_module(module_name)
    except ImportError:
        return None


def call_with_python_fallback(
    rust_fn: Optional[Callable[..., tuple[bool, Any]]],
    python_fn: Callable[..., Any],
    *args: Any,
    **kwargs: Any,
) -> Any:
    """Invoke a fail-closed (handled, value) Rust helper with Python fallback."""
    if os.environ.get("AGENTHARBOR_RS_SDK_SHADOW", "0") != "1" or rust_fn is None:
        return python_fn(*args, **kwargs)
    handled, value = rust_fn(*args, **kwargs)
    if handled:
        return value
    return python_fn(*args, **kwargs)
```

Notice that this pattern introduces zero hard dependency on Rust and never masks unexpected Python errors raised by `python_fn`.

## Returning to Pure-Python Mode

Unset `AGENTHARBOR_RS_SDK_SHADOW` (or set it back to `0`) and uninstall the optional wheel(s) if you want a clean pure-Python environment.
