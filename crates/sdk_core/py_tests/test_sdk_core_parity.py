"""Offline parity test suite for crates/sdk_core.

condensed, behaviour-pinned parity harness covering agentharbor.domain and
agentharbor.params against the optional pure-Rust sdk_core PyO3 extension.

Set PARITY_REQUIRE_WHEELS=1 to fail if the compiled sdk_core wheel is absent.
"""
from __future__ import annotations

import ast
import importlib
import importlib.util
import os
import pathlib
import sys
import types
import unittest

CRATE_DIR = pathlib.Path(__file__).resolve().parents[1]
REPO_ROOT = pathlib.Path(__file__).resolve().parents[3]
SRC_PKG = REPO_ROOT / "python" / "src" / "agentharbor"
REQUIRE_WHEELS = os.environ.get("PARITY_REQUIRE_WHEELS") == "1"


def _load_reference_modules() -> tuple[types.ModuleType, types.ModuleType, types.ModuleType]:
    """Load errors, domain, and params via importlib without importing httpx/x402."""
    pkg_name = "_agentharbor_ref"
    pkg = types.ModuleType(pkg_name)
    pkg.__path__ = [str(SRC_PKG)]
    sys.modules[pkg_name] = pkg

    def _load(mod_name: str, filename: str) -> types.ModuleType:
        full_name = f"{pkg_name}.{mod_name}"
        spec = importlib.util.spec_from_file_location(full_name, SRC_PKG / filename)
        if spec is None or spec.loader is None:
            raise ImportError(f"Could not load {filename}")
        module = importlib.util.module_from_spec(spec)
        sys.modules[full_name] = module
        spec.loader.exec_module(module)
        return module

    errors_mod = _load("errors", "errors.py")
    domain_mod = _load("domain", "domain.py")
    params_mod = _load("params", "params.py")
    return errors_mod, domain_mod, params_mod


def _load_rust_wheel() -> types.ModuleType | None:
    try:
        return importlib.import_module("sdk_core")
    except ImportError:
        return None


ERRORS, REF_DOMAIN, REF_PARAMS = _load_reference_modules()
RUST_CORE = _load_rust_wheel()

VALID_DOMAINS = [
    ("example.com", "example.com"),
    ("Example.COM", "example.com"),
    ("  mailchimp.com  ", "mailchimp.com"),
    ("example.com.", "example.com"),
    ("sub.example.co.uk", "sub.example.co.uk"),
    ("xn--bcher-kva.example", "xn--bcher-kva.example"),
    ("example.xn--p1ai", "example.xn--p1ai"),
    ("a-b.io", "a-b.io"),
]

INVALID_DOMAINS = [
    "",
    "   ",
    "example",
    "https://example.com",
    "example.com/path",
    "example.com:443",
    "user@example.com",
    "127.0.0.1",
    "127.1",
    "0x7f.1",
    "localhost",
    "printer.local",
    "db.internal",
    "-bad.com",
    "bad-.com",
    "exa mple.com",
    "example.c0m",
    "a" * 64 + ".com",
    ("a" * 62 + ".") * 5 + "com",
    "example..com",
    "[::1]",
    None,
    42,
]

SEC_VALID = [
    (("AAPL", None, 5, None), {"ticker": "AAPL", "filings": "5"}),
    ((None, 320193, None, "10-K,8-K"), {"cik": "320193", "forms": "10-K,8-K"}),
]

SEC_INVALID = [
    (None, None, None, None),
    ("AAPL", "320193", None, None),
    ("AAPL inc", None, None, None),
    (None, "12a", None, None),
    ("AAPL", None, 26, None),
    ("AAPL", None, True, None),
]

RECALLS_VALID = [
    (("consumer", "stroller", None, None, None, 3),
     {"category": "consumer", "query": "stroller", "limit": "3"}),
    (("vehicle", None, "honda", "civic", 2020, None),
     {"category": "vehicle", "make": "honda", "model": "civic", "year": "2020"}),
]

RECALLS_INVALID = [
    ("toys", "lego", None, None, None, None),
    ("consumer", None, None, None, None, None),
    ("consumer", "x", None, None, None, None),
    ("consumer", "stroller", "honda", None, None, None),
    ("vehicle", "civic", None, None, None, None),
    ("vehicle", None, "honda", "civic", None, None),
    ("vehicle", None, "honda", "civic", "20", None),
    ("food", "flour", None, None, None, 0),
]

PKG_VALID = [
    (("pypi", "requests", "2.25.0"),
     {"ecosystem": "pypi", "name": "requests", "version": "2.25.0"}),
    (("NPM", "@types/node", None),
     {"ecosystem": "npm", "name": "@types/node"}),
]

PKG_INVALID = [
    ("pip", "requests", None),
    ("pypi", "", None),
]

PDF_VALID = [
    (("https://www.irs.gov/pub/irs-pdf/fw9.pdf", "1-2"),
     {"url": "https://www.irs.gov/pub/irs-pdf/fw9.pdf", "pages": "1-2"}),
    (("https://example.com/report.pdf", "1, 3, 5-7"),
     {"url": "https://example.com/report.pdf", "pages": "1,3,5-7"}),
]

PDF_INVALID = [
    ("ftp://example.com/a.pdf", None),
    ("http://127.0.0.1/a.pdf", None),
    ("http://localhost/a.pdf", None),
    ("http://169.254.169.254/latest/meta-data", None),
    ("http://10.0.0.60/secret.pdf", None),
    ("http://[::1]/a.pdf", None),
    ("http://printer.local/a.pdf", None),
    ("https://user:pass@example.com/a.pdf", None),
    ("https://example.com/a.pdf", "one"),
]


class TestReferenceContracts(unittest.TestCase):
    def test_domain_reference(self) -> None:
        for raw, expected in VALID_DOMAINS:
            self.assertEqual(REF_DOMAIN.validate_domain(raw), expected)
        for bad in INVALID_DOMAINS:
            with self.assertRaises(ERRORS.InvalidDomain):
                REF_DOMAIN.validate_domain(bad)

    def test_params_reference(self) -> None:
        for args, expected in SEC_VALID:
            self.assertEqual(REF_PARAMS.sec_company_params(*args), expected)
        for args in SEC_INVALID:
            with self.assertRaises(ERRORS.InvalidInput):
                REF_PARAMS.sec_company_params(*args)

        for args, expected in RECALLS_VALID:
            self.assertEqual(REF_PARAMS.recalls_params(*args), expected)
        for args in RECALLS_INVALID:
            with self.assertRaises(ERRORS.InvalidInput):
                REF_PARAMS.recalls_params(*args)

        for args, expected in PKG_VALID:
            self.assertEqual(REF_PARAMS.package_check_params(*args), expected)
        for args in PKG_INVALID:
            with self.assertRaises(ERRORS.InvalidInput):
                REF_PARAMS.package_check_params(*args)

        for args, expected in PDF_VALID:
            self.assertEqual(REF_PARAMS.pdf_extract_params(*args), expected)
        for args in PDF_INVALID:
            with self.assertRaises(ERRORS.InvalidInput):
                REF_PARAMS.pdf_extract_params(*args)


class TestStaticCrateGuards(unittest.TestCase):
    def test_rust_source_safety_and_hygiene(self) -> None:
        lib_rs = (CRATE_DIR / "src" / "lib.rs").read_text(encoding="utf-8")
        cargo_toml = (CRATE_DIR / "Cargo.toml").read_text(encoding="utf-8")

        self.assertIn("#![forbid(unsafe_code)]", lib_rs)
        self.assertIn("catch_unwind", lib_rs)
        self.assertIn('version = "0.30"', cargo_toml)
        self.assertIn("abi3-py310", cargo_toml)

        prod_section = lib_rs.split("#[cfg(test)]", 1)[0]
        self.assertNotIn(".unwrap()", prod_section)
        self.assertNotIn(".expect(", prod_section)
        self.assertNotIn("panic!(", prod_section)
        self.assertNotIn("TcpStream", prod_section)
        self.assertNotIn("UdpSocket", prod_section)

    def test_no_network_imports_in_parity_suite(self) -> None:
        source = pathlib.Path(__file__).read_text(encoding="utf-8")
        tree = ast.parse(source)
        banned = {"httpx", "requests", "urllib", "socket", "http", "aiohttp"}
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                for alias in node.names:
                    self.assertNotIn(alias.name.split(".")[0], banned)
            elif isinstance(node, ast.ImportFrom) and node.module:
                self.assertNotIn(node.module.split(".")[0], banned)


class TestRustWheelParity(unittest.TestCase):
    def setUp(self) -> None:
        if RUST_CORE is None:
            if REQUIRE_WHEELS:
                self.fail("PARITY_REQUIRE_WHEELS=1 set, but sdk_core wheel is not importable")
            self.skipTest("sdk_core wheel not built in this environment")

    def test_constants_parity(self) -> None:
        self.assertEqual(RUST_CORE.domain_pattern(), (True, REF_DOMAIN.DOMAIN_PATTERN))
        self.assertEqual(RUST_CORE.recall_categories(), (True, list(REF_PARAMS.RECALL_CATEGORIES)))
        self.assertEqual(RUST_CORE.ecosystems(), (True, list(REF_PARAMS.ECOSYSTEMS)))

    def test_domain_parity(self) -> None:
        for raw, expected in VALID_DOMAINS:
            self.assertEqual(RUST_CORE.validate_domain(raw), (True, expected))
        for bad in INVALID_DOMAINS:
            self.assertEqual(RUST_CORE.validate_domain(bad), (False, None))

    def test_sec_company_parity(self) -> None:
        for args, expected in SEC_VALID:
            self.assertEqual(RUST_CORE.sec_company_params(*args), (True, expected))
        for args in SEC_INVALID:
            self.assertEqual(RUST_CORE.sec_company_params(*args), (False, None))

    def test_recalls_parity(self) -> None:
        for args, expected in RECALLS_VALID:
            self.assertEqual(RUST_CORE.recalls_params(*args), (True, expected))
        for args in RECALLS_INVALID:
            self.assertEqual(RUST_CORE.recalls_params(*args), (False, None))

    def test_package_check_parity(self) -> None:
        for args, expected in PKG_VALID:
            self.assertEqual(RUST_CORE.package_check_params(*args), (True, expected))
        for args in PKG_INVALID:
            self.assertEqual(RUST_CORE.package_check_params(*args), (False, None))

    def test_pdf_extract_parity(self) -> None:
        for args, expected in PDF_VALID:
            self.assertEqual(RUST_CORE.pdf_extract_params(*args), (True, expected))
        for args in PDF_INVALID:
            self.assertEqual(RUST_CORE.pdf_extract_params(*args), (False, None))


if __name__ == "__main__":
    unittest.main()
