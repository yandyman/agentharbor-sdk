"""Offline contract tests for the Python `agentharbor` SDK.

Covers all six public-surface contract dimensions without network access or live funds:
  1. Valid requests, metadata preservation, sync/async parity, and LangChain tool adapters.
  2. Malformed, hostile, control-byte, Unicode-digit, and SSRF URL inputs.
  3. Authentication/key redaction, base-URL transport safety, and x402 budget-guard invariants.
  4. Oversized inputs, multi-option `accepts[]` arrays, and error-detail truncation bounds.
  5. Deterministic error taxonomy (`AgentHarborError` hierarchy and `.charged` tri-state).
  6. Package version metadata, public-repository hygiene, and Python/JS/`mcp` parity.

Known contract gaps on `main` are marked `xfail` (`SDK-PY-01` .. `SDK-PY-07`) so CI stays
green while keeping every defect executable and visible under `pytest -q -rs`.
"""
from __future__ import annotations

import asyncio
import decimal
import json
import re
import sys
import types
from decimal import Decimal
from pathlib import Path

import httpx

import agentharbor
from agentharbor import (
    DEFAULT_BASE_URL,
    DOMAIN_PATTERN,
    NETWORK,
    PAY_TO,
    PRICES_USD,
    TOOL_SPECS,
    USDC_BASE,
    AgentHarbor,
    AgentHarborError,
    AgentHarborSync,
    APIError,
    InvalidDomain,
    InvalidInput,
    MalformedPaymentRequired,
    NotCharged,
    OutcomeUnknown,
    PaymentFailed,
    PaymentRefused,
    PriceTooHigh,
    Quote,
    RequestFailed,
    Result,
    UnexpectedPayee,
    UnsupportedNetwork,
    WalletRequired,
    __version__,
    check_payment_required,
    validate_domain,
)
from agentharbor.params import (
    package_check_params,
    pdf_extract_params,
    recalls_params,
    sec_company_params,
)
from agentharbor.payment import (
    decode_payment_required,
    decode_payment_response,
    evaluate_requirement,
    make_policy,
    usd_to_atomic,
)
from helpers import ACCOUNT, FakeGateway, b64json, fake_payer, payment_required, requirement

try:
    import pytest

    def xfail_contract(reason: str):
        return pytest.mark.xfail(reason=reason)

except ImportError:  # pragma: no cover - local fallback when running without pytest
    pytest = None  # type: ignore[assignment]

    def xfail_contract(reason: str):
        def _decorator(fn):
            fn.__xfail_reason__ = reason
            return fn

        return _decorator


REPO_ROOT = Path(__file__).resolve().parents[2]
PYTHON_ROOT = REPO_ROOT / "python"
JS_ROOT = REPO_ROOT / "js"
MCP_README = REPO_ROOT / "mcp" / "README.md"
OTHER_PAYEE = "0x1111111111111111111111111111111111111111"
SEPOLIA_USDC = "0x036CbD53842c5426634e7929541eC2318f3dCF7e"


def _run(coro):
    return asyncio.run(coro)


def _assert_raises(exc_type, fn, *args, **kwargs):
    try:
        fn(*args, **kwargs)
    except exc_type as exc:
        return exc
    except BaseException as exc:
        raise AssertionError(
            f"Expected {exc_type.__name__}, got {type(exc).__name__}: {exc}"
        ) from exc
    raise AssertionError(f"Expected {exc_type.__name__}, but call succeeded")


def _echo_paid(request: httpx.Request) -> httpx.Response:
    return httpx.Response(
        200,
        json={
            "path": request.url.path,
            "params": dict(request.url.params),
            # Deliberately collide with Result attribute names to test key preservation.
            "payment": "body-payment-field",
            "quote": "body-quote-field",
            "request_id": "body-request-id-field",
        },
        headers={
            "PAYMENT-RESPONSE": b64json(
                {"success": True, "transaction": "0xfeed", "network": NETWORK}
            ),
            "X-Request-ID": "req-contract-1",
        },
    )


# ---------------------------------------------------------------------------
# 1. Valid requests, metadata preservation, sync/async & LangChain parity
# ---------------------------------------------------------------------------


def test_contract_valid_website_and_public_data_calls_preserve_metadata_without_key_collision():
    calls = [
        ("company", ("example.com",), {}, "/company"),
        ("scrape", ("example.com",), {}, "/scrape"),
        ("ai_crawlers", ("example.com",), {}, "/ai-crawlers"),
        ("enrich", ("example.com",), {}, "/enrich"),
        ("audit", ("example.com",), {}, "/audit"),
        ("domain_verify", ("example.com",), {}, "/domain-verify"),
        ("sec_company", ("AAPL",), {"filings": 3, "forms": "10-K"}, "/sec-company"),
        ("recalls", ("consumer", "stroller"), {"limit": 2}, "/recalls"),
        ("package_check", ("pypi", "httpx", "0.27.0"), {}, "/package-check"),
        ("pdf_extract", ("https://example.com/report.pdf",), {"pages": "1-3"}, "/pdf-extract"),
    ]
    for method, args, kwargs, expected_path in calls:
        assert hasattr(AgentHarbor, method), f"AgentHarbor missing {method}"
        assert hasattr(AgentHarborSync, method), f"AgentHarborSync missing {method}"
        gw = FakeGateway(quote=payment_required(requirement("5000")), paid=_echo_paid)
        with fake_payer() as payers:
            client = AgentHarbor(
                account=ACCOUNT,
                transport=gw.transport(),
                base_url="https://gw.test/",
                max_price_usd=0.05,
            )
            res = _run(getattr(client, method)(*args, **kwargs))

        assert isinstance(res, Result) and isinstance(res, dict)
        assert res["path"] == expected_path
        # Dict keys colliding with Result metadata attributes remain intact in Python.
        assert res["payment"] == "body-payment-field"
        assert res["quote"] == "body-quote-field"
        assert res["request_id"] == "body-request-id-field"
        assert res.payment == {"success": True, "transaction": "0xfeed", "network": NETWORK}
        assert isinstance(res.quote, Quote) and res.quote.amount_atomic == 5000
        assert res.request_id == "req-contract-1"
        assert payers[0].signed == 1
        assert gw.requests[0].headers["user-agent"] == f"agentharbor-python/{__version__}"
        assert gw.requests[0].headers["accept"] == "application/json"


def test_contract_langchain_adapter_and_sync_loop_guard():
    from agentharbor.langchain import _run_sync, format_error

    not_charged = NotCharged("blocked", 422, {"charged": False})
    unknown = OutcomeUnknown("timed out after signature")
    charged_err = APIError("corrupt upstream 200", 200, "not-json")
    charged_err.charged = True

    assert "NotCharged (not charged)" in format_error(not_charged)
    assert "OutcomeUnknown (charge status unknown)" in format_error(unknown)
    assert "APIError (charged)" in format_error(charged_err)

    async def _inside_running_loop():
        sync_client = AgentHarborSync(transport=FakeGateway().transport(), base_url="https://gw.test")
        _assert_raises(RuntimeError, sync_client.catalog)
        async def _noop():
            return "ok"
        _assert_raises(RuntimeError, _run_sync, _noop())

    _run(_inside_running_loop())


# ---------------------------------------------------------------------------
# 2. Malformed, hostile, Unicode-digit, and SSRF inputs
# ---------------------------------------------------------------------------


def test_contract_hostile_domains_fail_locally_before_network():
    hostile_domains = [
        "",
        "   ",
        "example.com' OR '1'='1",
        "example.com;id",
        "example.com/../../etc/passwd",
        "example.com\r\nX-Injected: 1",
        "example.com\x00.evil.example",
        "127.0.0.1",
        "127.1",
        "0x7f.0.0.1",
        "0177.0.0.1",
        "[::1]",
        "service.localhost",
        "printer.local",
        "metadata.internal",
        "intranet.corp",
        "10.in-addr.arpa",
        "hidden.onion",
        "a" * 64 + ".com",
        ("b" * 62 + ".") * 5 + "com",
        None,
        True,
        {"domain": "example.com"},
    ]
    gw = FakeGateway()
    client = AgentHarbor(account=ACCOUNT, transport=gw.transport(), base_url="https://gw.test")
    for raw in hostile_domains:
        err = _assert_raises(InvalidDomain, _run, client.company(raw))  # type: ignore[arg-type]
        assert isinstance(err, InvalidInput)
        assert isinstance(err, ValueError)
        assert err.charged is False
    assert gw.requests == []


@xfail_contract(
    "SDK-PY-01: pdf_extract_params accepts loopback, metadata, shorthand IPv4, internal TLDs, and userinfo URLs"
)
def test_contract_pdf_extract_rejects_non_public_and_credentialed_urls():
    unsafe_urls = [
        "http://127.0.0.1/doc.pdf",
        "http://127.1/doc.pdf",
        "http://0x7f.0.0.1/doc.pdf",
        "http://169.254.169.254/latest/meta-data",
        "http://192.0.2.1/doc.pdf",
        "http://[::1]/doc.pdf",
        "http://internal.local/doc.pdf",
        "https://user:secret@example.com/doc.pdf",
    ]
    for bad_url in unsafe_urls:
        err = _assert_raises(InvalidInput, pdf_extract_params, bad_url, None)
        assert err.charged is False


@xfail_contract(
    "SDK-PY-02: str.isdigit() in params._int and payment.evaluate_requirement accepts Unicode superscript/fullwidth digits"
)
def test_contract_numeric_params_and_quotes_reject_unicode_superscript_and_fullwidth_digits():
    # Superscript '²' satisfies str.isdigit() == True, causing int('²') to raise raw ValueError
    # instead of InvalidInput / MalformedPaymentRequired; fullwidth '５' silently coerces to 5.
    err_sup = _assert_raises(InvalidInput, sec_company_params, "AAPL", None, "²", None)
    assert err_sup.charged is False
    _assert_raises(InvalidInput, sec_company_params, "AAPL", None, "５", None)
    _assert_raises(InvalidInput, recalls_params, "consumer", "stroller", None, None, None, "²")

    bad_quote = evaluate_requirement_probe = lambda: evaluate_requirement(
        requirement(amount="²"), max_atomic=50000
    )
    _assert_raises(MalformedPaymentRequired, evaluate_requirement_probe)
    _ = bad_quote


@xfail_contract(
    "SDK-PY-03: package_check_params allows control/traversal chars and pdf_extract_params allows 0, inverted, and >30 page ranges"
)
def test_contract_package_and_pdf_page_params_reject_control_chars_and_inverted_ranges():
    _assert_raises(InvalidInput, package_check_params, "pypi", "pkg\x00evil", "1.0")
    _assert_raises(InvalidInput, package_check_params, "npm", "../../etc/passwd", "1.0\r\nX:1")
    _assert_raises(InvalidInput, pdf_extract_params, "https://example.com/a.pdf", "0")
    _assert_raises(InvalidInput, pdf_extract_params, "https://example.com/a.pdf", "10-2")
    _assert_raises(InvalidInput, pdf_extract_params, "https://example.com/a.pdf", "1-500")


# ---------------------------------------------------------------------------
# 3. Auth, Base URL transport safety & budget guard invariants
# ---------------------------------------------------------------------------


def test_contract_budget_guard_and_x_payment_legacy_header():
    # x-payment legacy retry header is recognised alongside payment-signature
    def _legacy_unpaid(request: httpx.Request) -> httpx.Response:
        if "x-payment" in request.headers:
            return httpx.Response(
                200,
                json={"domain": "example.com", "ok": True},
                headers={"X-Payment-Response": b64json({"transaction": "0xlegacy"})},
            )
        return httpx.Response(
            402,
            json={},
            headers={"PAYMENT-REQUIRED": payment_required(requirement("5000"))},
        )

    class LegacyHeaderPayer(httpx.AsyncBaseTransport):
        def __init__(self, account, policy, inner, network):
            self.inner = inner

        async def handle_async_request(self, request: httpx.Request) -> httpx.Response:
            first = await self.inner.handle_async_request(request)
            if first.status_code != 402:
                return first
            headers = dict(request.headers)
            headers["x-payment"] = "signed-legacy-token"
            return await self.inner.handle_async_request(
                httpx.Request(request.method, request.url, headers=headers)
            )

    gw = FakeGateway(unpaid=_legacy_unpaid)
    original = agentharbor.client._make_payer_transport
    agentharbor.client._make_payer_transport = LegacyHeaderPayer
    try:
        client = AgentHarbor(account=ACCOUNT, transport=gw.transport(), base_url="https://gw.test")
        res = _run(client.company("example.com"))
        assert res["ok"] is True
        assert res.payment == {"transaction": "0xlegacy"}
    finally:
        agentharbor.client._make_payer_transport = original


def test_contract_private_key_never_leaks_and_policy_blocks_non_mainnet_assets():
    secret_key = "0x" + "cd" * 32
    fake_eth = types.ModuleType("eth_account")

    class _Account:
        @staticmethod
        def from_key(k: str):
            if k != secret_key:
                raise ValueError(f"invalid secret material: {k}")
            return types.SimpleNamespace(address="0x00000000000000000000000000000000000000BB")

    fake_eth.Account = _Account  # type: ignore[attr-defined]
    prev = sys.modules.get("eth_account")
    sys.modules["eth_account"] = fake_eth
    try:
        client = AgentHarbor(private_key=secret_key)
        assert secret_key not in repr(client)
        assert secret_key not in json.dumps(vars(client), default=str)
        bad = _assert_raises(ValueError, AgentHarbor, private_key="0xbadc0ffee")
        assert "badc0ffee" not in str(bad)
        assert bad.__cause__ is None
    finally:
        if prev is None:
            sys.modules.pop("eth_account", None)
        else:
            sys.modules["eth_account"] = prev

    policy = make_policy(max_price_usd=0.05)
    assert policy(2, [requirement(asset=SEPOLIA_USDC), requirement(network="eip155:84532")]) == []


@xfail_contract(
    "SDK-PY-04: usd_to_atomic raises InvalidOperation/OverflowError on NaN/Infinity instead of ValueError and accepts bool=False"
)
def test_contract_usd_to_atomic_rejects_bool_nan_and_infinity_with_value_error():
    _assert_raises(ValueError, usd_to_atomic, False)  # type: ignore[arg-type]
    _assert_raises(ValueError, usd_to_atomic, float("nan"))
    _assert_raises(ValueError, usd_to_atomic, float("inf"))
    _assert_raises(ValueError, usd_to_atomic, Decimal("NaN"))


@xfail_contract(
    "SDK-PY-05: AgentHarbor accepts cleartext http://, non-HTTP schemes, and credentialed base_url values"
)
def test_contract_base_url_rejects_cleartext_http_and_embedded_credentials():
    for unsafe_base in (
        "http://x402.agentharbor.agency",
        "ftp://x402.agentharbor.agency",
        "https://user:pass@x402.agentharbor.agency",
    ):
        _assert_raises(ValueError, AgentHarbor, base_url=unsafe_base, account=ACCOUNT)


# ---------------------------------------------------------------------------
# 4. Oversized payloads, multi-accepts vetting & truncation bounds
# ---------------------------------------------------------------------------


def test_contract_oversized_inputs_and_error_detail_truncation():
    _assert_raises(InvalidDomain, validate_domain, "a" * 250 + ".example")
    _assert_raises(InvalidInput, sec_company_params, "A" * 11, None, None, None)
    _assert_raises(InvalidInput, sec_company_params, "AAPL", None, None, "10-K," * 30)
    _assert_raises(InvalidInput, recalls_params, "consumer", "x" * 101, None, None, None, None)
    _assert_raises(InvalidInput, package_check_params, "pypi", "p" * 215, None)
    _assert_raises(InvalidInput, pdf_extract_params, "https://example.com/" + "a" * 2050, None)
    _assert_raises(InvalidInput, pdf_extract_params, "https://example.com/a.pdf", "1," * 45)

    huge_html = "<html>" + ("E" * 5000) + "</html>"
    gw = FakeGateway(unpaid=httpx.Response(503, text=huge_html))
    client = AgentHarbor(transport=gw.transport(), base_url="https://gw.test")
    err = _assert_raises(NotCharged, _run, client.company("example.com"))
    assert err.status_code == 503
    assert err.charged is False
    assert isinstance(err.detail, str) and len(err.detail) == 500
    assert len(str(err)) <= 360


def test_contract_unpadded_payment_headers_and_large_accepts_refusal_order():
    raw_b64 = payment_required(requirement("5000")).rstrip("=")
    decoded = decode_payment_required(raw_b64)
    assert decoded["x402Version"] == 2

    many_bad = [requirement(network="eip155:1") for _ in range(40)] + [
        requirement(pay_to=OTHER_PAYEE),
        requirement("75000"),
    ]
    err = _assert_raises(
        PriceTooHigh,
        check_payment_required,
        payment_required(*many_bad),
        max_price_usd=0.05,
    )
    assert err.charged is False and err.quote["amount"] == "75000"


# ---------------------------------------------------------------------------
# 5. Deterministic error shapes & status codes
# ---------------------------------------------------------------------------


def test_contract_paid_error_taxonomy_and_charged_flags():
    error_classes = [
        InvalidInput,
        InvalidDomain,
        PaymentRefused,
        PriceTooHigh,
        UnexpectedPayee,
        UnsupportedNetwork,
        MalformedPaymentRequired,
        WalletRequired,
        PaymentFailed,
        RequestFailed,
        APIError,
        NotCharged,
        OutcomeUnknown,
    ]
    for cls in error_classes:
        assert issubclass(cls, AgentHarborError)

    for cf_status in (520, 522, 524, 527):
        gw = FakeGateway(paid=httpx.Response(cf_status, text="edge timeout"))
        with fake_payer():
            client = AgentHarbor(account=ACCOUNT, transport=gw.transport(), base_url="https://gw.test")
            err = _assert_raises(OutcomeUnknown, _run, client.enrich("example.com"))
            assert err.charged is None

    gw_non_json = FakeGateway(paid=httpx.Response(200, text="<html>bad upstream</html>"))
    with fake_payer():
        client = AgentHarbor(account=ACCOUNT, transport=gw_non_json.transport(), base_url="https://gw.test")
        api_err = _assert_raises(APIError, _run, client.company("example.com"))
        assert api_err.status_code == 200
        assert api_err.charged is True


@xfail_contract(
    "SDK-PY-06: catalog() raises raw json.JSONDecodeError on HTTP 200 non-JSON responses instead of APIError"
)
def test_contract_catalog_non_json_200_raises_typed_api_error():
    gw = FakeGateway()

    def _captive_portal(request: httpx.Request) -> httpx.Response:
        return httpx.Response(200, text="<html>captive portal</html>")

    client = AgentHarbor(transport=httpx.MockTransport(_captive_portal), base_url="https://gw.test")
    err = _assert_raises(APIError, _run, client.catalog())
    assert isinstance(err, AgentHarborError)
    assert err.charged is False
    _ = gw


# ---------------------------------------------------------------------------
# 6. Schema, protocol versioning, public hygiene & cross-SDK parity
# ---------------------------------------------------------------------------


def test_contract_python_version_pyproject_and_constants_sync():
    pyproject_text = (PYTHON_ROOT / "pyproject.toml").read_text(encoding="utf-8")
    m = re.search(r'^version\s*=\s*"([^"]+)"', pyproject_text, re.MULTILINE)
    assert m is not None and m.group(1) == __version__
    assert DEFAULT_BASE_URL == "https://x402.agentharbor.agency"
    assert NETWORK == "eip155:8453"
    assert re.fullmatch(r"0x[0-9a-fA-F]{40}", PAY_TO)
    assert re.fullmatch(r"0x[0-9a-fA-F]{40}", USDC_BASE)
    compiled = re.compile(DOMAIN_PATTERN)
    assert compiled.match("example.com") and not compiled.match("-bad.com")
    for exported in agentharbor.__all__:
        assert hasattr(agentharbor, exported), f"Missing __all__ attribute: {exported}"


def test_contract_public_repo_hygiene_and_secret_redaction():
    private_host_re = re.compile(
        r"\b(?:10\.\d{1,3}\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3})\b"
    )
    hex_key_re = re.compile(r"0x[0-9a-fA-F]{64}")
    checked = list((PYTHON_ROOT / "src").rglob("*.py")) + [MCP_README]
    for path in checked:
        text = path.read_text(encoding="utf-8")
        assert not private_host_re.search(text), f"Private RFC1918 literal found in {path.name}"
        assert not hex_key_re.search(text), f"64-hex private key literal found in {path.name}"


@xfail_contract(
    "SDK-PY-07: JS package (0.1.1, 5 routes/tools) and mcp/README.md lag Python 0.2.0 (10 routes, 6 tools, live /mcp)"
)
def test_contract_python_js_and_mcp_surface_parity():
    js_tools_src = (JS_ROOT / "src" / "tools.js").read_text(encoding="utf-8")
    js_index_src = (JS_ROOT / "src" / "index.js").read_text(encoding="utf-8")
    mcp_doc = MCP_README.read_text(encoding="utf-8")

    for spec in TOOL_SPECS:
        assert f'"{spec.name}"' in js_tools_src, f"JS TOOL_SPECS missing {spec.name}"
    for js_method in ("domainVerify", "secCompany", "recalls", "packageCheck", "pdfExtract"):
        assert js_method in js_index_src, f"JS client missing {js_method}"
    assert "does not exist yet" not in mcp_doc


if __name__ == "__main__":  # pragma: no cover - standalone runner when pytest is absent
    passed = xfailed = 0
    failures: list[str] = []
    for name, obj in list(globals().items()):
        if not name.startswith("test_") or not callable(obj):
            continue
        reason = getattr(obj, "__xfail_reason__", None)
        try:
            obj()
        except Exception as exc:
            if reason:
                xfailed += 1
                print(f"XFAIL {name}: {reason}")
            else:
                failures.append(f"FAIL {name}: {type(exc).__name__}: {exc}")
        else:
            if reason:
                print(f"XPASS {name}: {reason}")
            else:
                passed += 1
                print(f"PASS {name}")
    print(f"\nSummary: {passed} passed, {xfailed} xfailed, {len(failures)} failed")
    if failures:
        for line in failures:
            print(line, file=sys.stderr)
        sys.exit(1)
    assert isinstance(decimal.InvalidOperation(), ArithmeticError)
    _ = decode_payment_response(None)
