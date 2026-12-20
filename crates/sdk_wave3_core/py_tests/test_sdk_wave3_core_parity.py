"""Offline parity and static hygiene suite for `crates/sdk_wave3_core`.

Run without compiled wheel:
    python3 -m unittest crates/sdk_wave3_core/py_tests/test_sdk_wave3_core_parity.py

Require compiled wheel:
    PARITY_REQUIRE_WHEELS=1 python3 -m unittest crates/sdk_wave3_core/py_tests/test_sdk_wave3_core_parity.py
"""
from __future__ import annotations

import ast
import importlib
import importlib.util
import os
import pathlib
import re
import sys
import types
import unittest

CRATE_DIR = pathlib.Path(__file__).resolve().parents[1]
REPO_ROOT = CRATE_DIR.parents[1]
SRC_DIR = CRATE_DIR / "src"
PY_PKG_DIR = REPO_ROOT / "python" / "src" / "agentharbor"

REQUIRE_WHEELS = os.environ.get("PARITY_REQUIRE_WHEELS") == "1"


def _load_wheel():
    try:
        return importlib.import_module("sdk_wave3_core")
    except ImportError:
        return None


def _load_python_modules():
    """Load `_tools.py`, `errors.py`, and `langchain.py` via importlib with zero network imports."""
    pkg_name = "_ah_wave3_ref"
    if pkg_name in sys.modules:
        return (
            sys.modules[f"{pkg_name}._tools"],
            sys.modules[f"{pkg_name}.errors"],
            sys.modules[f"{pkg_name}.langchain"],
        )

    pkg = types.ModuleType(pkg_name)
    pkg.__path__ = [str(PY_PKG_DIR)]
    sys.modules[pkg_name] = pkg

    # Lightweight stub so importing langchain.py never pulls in httpx or client code.
    client_stub = types.ModuleType(f"{pkg_name}.client")

    class _DummyClient:
        pass

    client_stub.AgentHarbor = _DummyClient
    client_stub.AgentHarborSync = _DummyClient
    sys.modules[f"{pkg_name}.client"] = client_stub

    loaded = {}
    for mod_short in ("_tools", "errors", "langchain"):
        mod_path = PY_PKG_DIR / f"{mod_short}.py"
        spec = importlib.util.spec_from_file_location(f"{pkg_name}.{mod_short}", mod_path)
        if spec is None or spec.loader is None:
            raise RuntimeError(f"Could not create import spec for {mod_path}")
        mod = importlib.util.module_from_spec(spec)
        sys.modules[f"{pkg_name}.{mod_short}"] = mod
        spec.loader.exec_module(mod)
        loaded[mod_short] = mod

    return loaded["_tools"], loaded["errors"], loaded["langchain"]


def _strip_cfg_test(rs_text: str) -> str:
    idx = rs_text.find("#[cfg(test)]")
    return rs_text if idx == -1 else rs_text[:idx]


class TestStaticCrateHygiene(unittest.TestCase):
    def test_cargo_and_pyproject_pin_pyo3_abi3(self) -> None:
        cargo = (CRATE_DIR / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('pyo3 = { version = "0.30"', cargo)
        self.assertIn("abi3-py310", cargo)
        self.assertNotIn("reqwest", cargo)
        self.assertNotIn("ureq", cargo)
        self.assertNotIn("tokio", cargo)
        pyproject = (CRATE_DIR / "pyproject.toml").read_text(encoding="utf-8")
        self.assertIn("maturin", pyproject)

    def test_forbid_unsafe_catch_unwind_and_no_panics(self) -> None:
        lib_rs = (SRC_DIR / "lib.rs").read_text(encoding="utf-8")
        self.assertIn("#![forbid(unsafe_code)]", lib_rs)
        self.assertIn("catch_unwind", lib_rs)
        banned = re.compile(r"\b(?:unwrap|expect|panic!|todo!|unimplemented!)\b")
        for rs_file in sorted(SRC_DIR.glob("*.rs")):
            prod = _strip_cfg_test(rs_file.read_text(encoding="utf-8"))
            self.assertIsNone(
                banned.search(prod),
                f"Banned panic/unwrap token found in production section of {rs_file.name}",
            )

    def test_no_em_or_en_dashes(self) -> None:
        for path in sorted(CRATE_DIR.rglob("*")):
            if path.is_file() and path.suffix in {".rs", ".py", ".toml", ".md"}:
                text = path.read_text(encoding="utf-8")
                self.assertNotIn("\u2014", text, f"em dash found in {path}")
                self.assertNotIn("\u2013", text, f"en dash found in {path}")

    def test_python_target_modules_present_and_zero_network(self) -> None:
        self.assertTrue((PY_PKG_DIR / "_tools.py").is_file(), "_tools.py missing")
        self.assertTrue((PY_PKG_DIR / "errors.py").is_file(), "errors.py missing")
        self.assertTrue((PY_PKG_DIR / "langchain.py").is_file(), "langchain.py missing")
        for name in ("_tools.py", "errors.py"):
            tree = ast.parse((PY_PKG_DIR / name).read_text(encoding="utf-8"))
            imports = set()
            for node in ast.walk(tree):
                if isinstance(node, ast.Import):
                    imports.update(a.name for a in node.names)
                elif isinstance(node, ast.ImportFrom) and node.module:
                    imports.add(node.module)
            for forbidden in ("httpx", "urllib", "requests", "socket", "http"):
                self.assertNotIn(forbidden, imports, f"{name} imports network module {forbidden}")


class TestPythonReferenceBehavior(unittest.TestCase):
    def setUp(self) -> None:
        self.tools_mod, self.errors_mod, self.lc_mod = _load_python_modules()

    def test_tools_catalog_shape(self) -> None:
        self.assertEqual(len(self.tools_mod.TOOL_SPECS), 6)
        self.assertEqual(len(self.tools_mod.PRICES_USD), 6)
        self.assertEqual(self.tools_mod.PRICES_USD["/company"], "0.005")
        self.assertEqual(self.tools_mod.PRICES_USD["/domain-verify"], "0.005")

    def test_error_taxonomy_charged_flags(self) -> None:
        base = self.errors_mod.AgentHarborError
        self.assertIs(base.charged, False)
        self.assertIs(self.errors_mod.OutcomeUnknown.charged, None)
        self.assertIs(self.errors_mod.NotCharged.charged, False)
        self.assertTrue(issubclass(self.errors_mod.PriceTooHigh, self.errors_mod.PaymentRefused))
        self.assertTrue(issubclass(self.errors_mod.InvalidDomain, self.errors_mod.InvalidInput))

    def test_langchain_format_error(self) -> None:
        err = self.errors_mod.InvalidDomain("bad domain")
        self.assertEqual(self.lc_mod.format_error(err), "InvalidDomain (not charged): bad domain")
        unk = self.errors_mod.OutcomeUnknown("timed out")
        self.assertEqual(
            self.lc_mod.format_error(unk),
            "OutcomeUnknown (charge status unknown): timed out",
        )


class TestWheelParity(unittest.TestCase):
    def setUp(self) -> None:
        self.wheel = _load_wheel()
        if self.wheel is None:
            if REQUIRE_WHEELS:
                self.fail("PARITY_REQUIRE_WHEELS=1 but sdk_wave3_core wheel is not importable")
            self.skipTest("sdk_wave3_core wheel not built/installed in this environment")
        self.tools_mod, self.errors_mod, self.lc_mod = _load_python_modules()

    def test_tools_parity(self) -> None:
        self.assertEqual(self.wheel.domain_description(), (True, self.tools_mod.DOMAIN_DESCRIPTION))
        self.assertEqual(
            self.wheel.all_tool_names(),
            (True, [s.name for s in self.tools_mod.TOOL_SPECS]),
        )
        self.assertEqual(
            self.wheel.all_tool_methods(),
            (True, [s.method for s in self.tools_mod.TOOL_SPECS]),
        )
        self.assertEqual(
            self.wheel.all_tool_paths(),
            (True, [s.path for s in self.tools_mod.TOOL_SPECS]),
        )
        for spec in self.tools_mod.TOOL_SPECS:
            expected = (spec.name, spec.method, spec.path, spec.price_usd, spec.description)
            self.assertEqual(self.wheel.price_for_path(spec.path), (True, spec.price_usd))
            self.assertEqual(self.wheel.tool_spec_by_name(spec.name), (True, expected))
            self.assertEqual(self.wheel.tool_spec_by_method(spec.method), (True, expected))
            self.assertEqual(self.wheel.tool_spec_by_path(spec.path), (True, expected))
        self.assertEqual(self.wheel.price_for_path("/unknown"), (true_or_none := True, None))
        self.assertEqual(self.wheel.price_for_path("no-leading-slash"), (False, None))
        self.assertEqual(self.wheel.validate_price_usd("0.005"), (True, True))
        self.assertEqual(self.wheel.validate_price_usd("-1"), (True, False))

    def test_errors_parity(self) -> None:
        handled, names = self.wheel.all_error_types()
        self.assertTrue(handled)
        for name in names:
            cls = getattr(self.errors_mod, name)
            self.assertEqual(self.wheel.is_known_error_type(name), (True, True))
            self.assertEqual(self.wheel.error_charged_status(name), (True, cls.charged))
            parent_cls = cls.__bases__[0]
            expected_parent = None if name == "AgentHarborError" else parent_cls.__name__
            self.assertEqual(self.wheel.error_parent(name), (True, expected_parent))
            for other in names:
                other_cls = getattr(self.errors_mod, other)
                self.assertEqual(
                    self.wheel.is_subclass_of(name, other),
                    (True, issubclass(cls, other_cls)),
                )
        self.assertEqual(self.wheel.error_charged_status("MissingError"), (False, None))
        self.assertEqual(self.wheel.is_subclass_of("MissingError", "AgentHarborError"), (False, False))

    def test_langchain_helpers_parity(self) -> None:
        for err in (
            self.errors_mod.InvalidDomain("bad host"),
            self.errors_mod.OutcomeUnknown("timeout"),
            self.errors_mod.NotCharged("gateway 502", 502),
        ):
            expected = self.lc_mod.format_error(err)
            self.assertEqual(
                self.wheel.format_error(type(err).__name__, str(err), err.charged),
                (True, expected),
            )
        self.assertEqual(self.wheel.format_error("", "msg", False), (False, ""))
        self.assertEqual(
            self.wheel.select_tool_names(None),
            (True, [s.name for s in self.tools_mod.TOOL_SPECS]),
        )
        self.assertEqual(
            self.wheel.select_tool_names(["audit", "agentharbor_company"]),
            (True, ["agentharbor_company", "agentharbor_audit"]),
        )


if __name__ == "__main__":
    unittest.main()
