"""Offline contract checks for the CI test workflow."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
STAGED = REPO_ROOT / "ci" / "test.workflow.yml"
LIVE = REPO_ROOT / ".github" / "workflows" / "test.yml"
SHA_PIN_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+@[0-9a-f]{40}\b")


def workflow_path() -> Path:
    return STAGED if STAGED.is_file() else LIVE


class TestCiWorkflow(unittest.TestCase):
    def test_workflow_pins_actions_caches_pip_and_bounds_peer_deps(self) -> None:
        path = workflow_path()
        self.assertTrue(path.is_file(), f"missing workflow at {STAGED} or {LIVE}")
        raw = path.read_text(encoding="utf-8")

        self.assertIn("contents: read", raw)
        self.assertIn("concurrency:", raw)
        self.assertIn("cancel-in-progress:", raw)
        self.assertEqual(raw.count("persist-credentials: false"), 4)
        self.assertEqual(raw.count("cache: pip"), 2)
        self.assertEqual(raw.count("cache-dependency-path: python/pyproject.toml"), 2)

        for line in raw.splitlines():
            stripped = line.strip()
            if stripped.startswith("- uses:") or stripped.startswith("uses:"):
                ref = stripped.split("uses:", 1)[1].strip().split()[0]
                self.assertRegex(ref, SHA_PIN_RE, f"unpinned action reference: {ref}")

        for pkg_spec in (
            '"@x402/fetch@^2.13.0"',
            '"@x402/evm@^2.13.0"',
            '"viem@^2.0.0"',
            '"ai@^5.0.52"',
            '"zod@^4.6.6"',
        ):
            self.assertIn(pkg_spec, raw)


if __name__ == "__main__":
    unittest.main()
