"""Offline parity and static hygiene tests for `sdk_wave2_core`.

Condensed, behaviour-pinned parity suite:
- Static Rust hygiene checks run without compiled wheels.
- Reference behaviour checks verify the deterministic corpus, default-off shadow
  semantics, and benchmark referee contract offline.
- Compiled-wheel differential checks load `sdk_wave2_core` via `importlib` and
  enforce `PARITY_REQUIRE_WHEELS=1` when set.
"""
from __future__ import annotations

import importlib
import os
from pathlib import Path
import re
import sys
import unittest

CRATE_ROOT = Path(__file__).resolve().parents[1]
REPO_ROOT = CRATE_ROOT.parents[1]
SRC_DIR = CRATE_ROOT / "src"

DEFAULT_SHADOW_FLAG = "AGENTHARBOR_RS_SDK_SHADOW"
FNV_OFFSET_BASIS = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3
MASK64 = (1 << 64) - 1


def _load_wheel():
    require = os.getenv("PARITY_REQUIRE_WHEELS", "0") == "1"
    try:
        return importlib.import_module("sdk_wave2_core")
    except ModuleNotFoundError as exc:
        if require:
            raise AssertionError(
                "PARITY_REQUIRE_WHEELS=1 but sdk_wave2_core wheel is not importable"
            ) from exc
        return None


def _ref_parse_shadow_mode(raw: str | None) -> bool:
    if raw is None:
        return False
    return raw.strip().lower() in {"1", "true", "yes", "on"}


def _ref_fnv1a(items: list[str]) -> int:
    h = FNV_OFFSET_BASIS
    for item in items:
        for b in item.encode("utf-8"):
            h ^= b
            h = (h * FNV_PRIME) & MASK64
        h ^= 0xFF
        h = (h * FNV_PRIME) & MASK64
    return h


def _ref_compare_shadow(
    flag_raw: str | None,
    py_ok: bool,
    py_val: str,
    rs_handled: bool,
    rs_ok: bool,
    rs_val: str,
) -> tuple[str, str]:
    if not _ref_parse_shadow_mode(flag_raw):
        return ("skip", "shadow_disabled")
    if not rs_handled:
        return ("declined", "native_declined_fail_closed")
    if py_ok != rs_ok:
        return ("mismatch", f"ok_mismatch:py={str(py_ok).lower()}:rs={str(rs_ok).lower()}")
    if py_ok and py_val != rs_val:
        return ("mismatch", f"value_mismatch:py={py_val}:rs={rs_val}")
    return ("match", "ok")


def _ref_normalize_pairs(pairs: list[tuple[str, str]]) -> str:
    return "&".join(f"{k}={v}" for k, v in sorted(pairs))


def _ref_nearest_rank(sorted_vals: list[int], pct_num: int, pct_den: int) -> int:
    n = len(sorted_vals)
    rank = (n * pct_num + pct_den - 1) // pct_den
    idx = min(max(rank - 1, 0), n - 1)
    return sorted_vals[idx]


def _ref_evaluate_referee(
    baseline_ns: list[int], candidate_ns: list[int], max_ratio: float
) -> tuple[str, float, float, float]:
    import math

    if not math.isfinite(max_ratio) or max_ratio <= 0.0:
        return ("invalid", 0.0, 0.0, 0.0)
    if not baseline_ns or not candidate_ns:
        return ("invalid", 0.0, 0.0, 0.0)
    base_p50 = float(_ref_nearest_rank(sorted(baseline_ns), 50, 100))
    cand_p50 = float(_ref_nearest_rank(sorted(candidate_ns), 50, 100))
    if base_p50 <= 0.0:
        return ("invalid", base_p50, cand_p50, 0.0)
    ratio = cand_p50 / base_p50
    if ratio <= 1.0:
        verdict = "pass"
    elif ratio <= max_ratio:
        verdict = "warn"
    else:
        verdict = "fail"
    return (verdict, base_p50, cand_p50, ratio)


def _strip_cfg_test(source: str) -> str:
    marker = "#[cfg(test)]"
    idx = source.find(marker)
    return source if idx == -1 else source[:idx]


class TestStaticRustHygiene(unittest.TestCase):
    def test_cargo_manifest_contract(self) -> None:
        cargo = (CRATE_ROOT / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn('name = "sdk_wave2_core"', cargo)
        self.assertIn('pyo3 = { version = "0.30"', cargo)
        self.assertIn("abi3-py310", cargo)
        self.assertNotIn("reqwest", cargo)
        self.assertNotIn("tokio", cargo)
        self.assertNotIn("hyper", cargo)

    def test_forbid_unsafe_and_catch_unwind(self) -> None:
        lib_rs = (SRC_DIR / "lib.rs").read_text(encoding="utf-8")
        self.assertIn("#![forbid(unsafe_code)]", lib_rs)
        self.assertIn("catch_unwind", lib_rs)

    def test_no_panics_outside_tests(self) -> None:
        banned = re.compile(r"\.(?:unwrap|expect)\s*\(|\b(?:panic|todo|unimplemented|unreachable)!")
        for rs_file in sorted(SRC_DIR.glob("*.rs")):
            prod = _strip_cfg_test(rs_file.read_text(encoding="utf-8"))
            self.assertIsNone(
                banned.search(prod),
                f"Disallowed panic/unwrap/expect found in production code of {rs_file.name}",
            )


class TestReferenceBehaviour(unittest.TestCase):
    def test_shadow_flag_default_off(self) -> None:
        for val in (None, "", "0", "false", "no", "off", "unknown"):
            self.assertFalse(_ref_parse_shadow_mode(val))
        for val in ("1", "true", " TRUE ", "yes", "on"):
            self.assertTrue(_ref_parse_shadow_mode(val))

    def test_shadow_compare_fail_closed(self) -> None:
        self.assertEqual(
            _ref_compare_shadow("0", True, "example.com", True, True, "example.com")[0],
            "skip",
        )
        self.assertEqual(
            _ref_compare_shadow("1", True, "example.com", False, False, "")[0],
            "declined",
        )
        self.assertEqual(
            _ref_compare_shadow("1", True, "example.com", True, True, "example.com")[0],
            "match",
        )
        self.assertEqual(
            _ref_compare_shadow("1", True, "example.com", True, False, "")[0],
            "mismatch",
        )

    def test_fnv1a_and_pairs_deterministic(self) -> None:
        self.assertEqual(_ref_fnv1a(["a", "b"]), _ref_fnv1a(["a", "b"]))
        self.assertNotEqual(_ref_fnv1a(["a", "b"]), _ref_fnv1a(["b", "a"]))
        self.assertEqual(_ref_normalize_pairs([("b", "2"), ("a", "1")]), "a=1&b=2")

    def test_bench_referee_verdicts(self) -> None:
        base = [100, 100, 100, 100]
        self.assertEqual(_ref_evaluate_referee(base, [80, 90, 95, 100], 1.15)[0], "pass")
        self.assertEqual(_ref_evaluate_referee(base, [110, 110, 110, 110], 1.15)[0], "warn")
        self.assertEqual(_ref_evaluate_referee(base, [150, 150, 150, 150], 1.15)[0], "fail")
        self.assertEqual(_ref_evaluate_referee([], [100], 1.15)[0], "invalid")

    def test_domain_canonical_vectors_match_sdk_when_present(self) -> None:
        py_src = REPO_ROOT / "python" / "src"
        if not (py_src / "agentharbor" / "domain.py").exists():
            self.skipTest("Standalone layout without python/src/agentharbor/domain.py")
        sys.path.insert(0, str(py_src))
        try:
            domain_mod = importlib.import_module("agentharbor.domain")
            errors_mod = importlib.import_module("agentharbor.errors")
        finally:
            if str(py_src) in sys.path:
                sys.path.remove(str(py_src))
        self.assertEqual(domain_mod.validate_domain("  EXAMPLE.COM. "), "example.com")
        with self.assertRaises(errors_mod.InvalidDomain):
            domain_mod.validate_domain("app.localhost")


class TestCompiledWheelParity(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = _load_wheel()

    def _require_mod(self):
        if self.mod is None:
            self.skipTest("sdk_wave2_core wheel not built (set PARITY_REQUIRE_WHEELS=1 to fail)")
        return self.mod

    def test_wheel_shadow_flag_and_compare(self) -> None:
        mod = self._require_mod()
        self.assertEqual(mod.default_shadow_flag_name(), (True, DEFAULT_SHADOW_FLAG))
        self.assertEqual(mod.parse_shadow_mode(None), (True, False))
        self.assertEqual(mod.parse_shadow_mode("0"), (True, False))
        self.assertEqual(mod.parse_shadow_mode("1"), (True, True))
        self.assertEqual(
            mod.compare_domain_shadow("0", True, "example.com", True, True, "example.com"),
            (True, ("skip", "shadow_disabled")),
        )
        self.assertEqual(
            mod.compare_domain_shadow("1", True, "example.com", False, False, ""),
            (True, ("declined", "native_declined_fail_closed")),
        )

    def test_wheel_corpus_and_fingerprint(self) -> None:
        mod = self._require_mod()
        ok1, c1 = mod.generate_domain_stress_corpus(42, 64)
        ok2, c2 = mod.generate_domain_stress_corpus(42, 64)
        self.assertTrue(ok1 and ok2)
        self.assertEqual(c1, c2)
        self.assertEqual(len(c1), 64)
        items = [row[1] for row in c1]
        self.assertEqual(mod.corpus_fingerprint(items), (True, _ref_fnv1a(items)))

    def test_wheel_params_corpus_and_pairs(self) -> None:
        mod = self._require_mod()
        ok, p1 = mod.generate_param_stress_corpus(7, 40)
        self.assertTrue(ok)
        self.assertEqual(len(p1), 40)
        self.assertEqual(mod.normalize_canonical_pairs([("b", "2"), ("a", "1")]), (True, "a=1&b=2"))

    def test_wheel_bench_referee(self) -> None:
        mod = self._require_mod()
        ok, summary = mod.summarize_samples_ns([10, 20, 30, 40])
        self.assertTrue(ok)
        self.assertIsNotNone(summary)
        ok_r, res = mod.evaluate_referee([100, 100, 100], [90, 90, 90], 1.15)
        self.assertTrue(ok_r)
        self.assertEqual(res[0], "pass")


if __name__ == "__main__":
    unittest.main()
