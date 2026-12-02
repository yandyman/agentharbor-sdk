// Offline contract tests for the JavaScript/TypeScript `agentharbor` SDK.
//
// Covers all six public-surface contract dimensions without network access or npm dependencies:
//   1. Valid requests, frozen client/spec invariants, TypeScript `.d.ts` parity, and AI SDK tools.
//   2. Malformed, hostile, control-byte, and prototype-pollution inputs.
//   3. Wallet/key redaction, base-URL transport safety, and x402 budget-guard invariants.
//   4. Oversized inputs, multi-option `accepts[]` refusal priority, and truncation bounds.
//   5. Deterministic error shapes (`AgentHarborError` hierarchy, `.charged`, receipt decoding).
//   6. Package version sync, public-repository hygiene, and Python 0.2.0 cross-SDK parity.
//
// Known contract gaps on `main` are marked `{ todo: "..." }` (`SDK-JS-01` .. `SDK-JS-06`) so
// `node --test` executes every assertion, reports TAP `# TODO` diagnostics, and exits 0.

import assert from "node:assert/strict";
import fs from "node:fs";
import { test } from "node:test";

import * as sdk from "../src/index.js";
import {
  APIError,
  AgentHarborError,
  DEFAULT_BASE_URL,
  DOMAIN_PATTERN,
  InvalidDomain,
  MalformedPaymentRequired,
  NETWORK,
  NotCharged,
  OutcomeUnknown,
  PAY_TO,
  PRICES_USD,
  PaymentFailed,
  PaymentRefused,
  PriceTooHigh,
  RequestFailed,
  TOOL_SPECS,
  USDC_BASE,
  UnexpectedPayee,
  UnsupportedNetwork,
  VERSION,
  WalletRequired,
  checkPaymentRequired,
  createAgentHarbor,
  decodePaymentRequired,
  decodePaymentResponse,
  makePolicy,
  usdToAtomic,
  validateDomain,
} from "../src/index.js";
import { DOMAIN_DESCRIPTION, buildTools } from "../src/tools.js";
import { ACCOUNT, OTHER, b64json, fakeGateway, fakeX402, paymentRequired, requirement } from "./helpers.js";

const BASE = "https://gw.test";
const SEPOLIA_USDC = "0x036CbD53842c5426634e7929541eC2318f3dCF7e";

function setup(gwOpts = {}, clientOpts = {}) {
  const gw = fakeGateway(gwOpts);
  const x = fakeX402();
  const client = createAgentHarbor({
    baseUrl: `${BASE}///`,
    fetch: gw.fetch,
    account: ACCOUNT,
    x402: x.modules,
    ...clientOpts,
  });
  return { gw, x, client };
}

// ---------------------------------------------------------------------------
// 1. Valid requests, frozen invariants, TypeScript .d.ts & AI SDK adapters
// ---------------------------------------------------------------------------

test("contract: valid calls preserve body, non-enumerable metadata, headers, and frozen shape", async () => {
  const { gw, x, client } = setup();
  assert.ok(Object.isFrozen(client));
  assert.ok(Object.isFrozen(TOOL_SPECS));
  assert.ok(Object.isFrozen(PRICES_USD));
  assert.equal(client.baseUrl, BASE);

  const res = await client.company("Example.COM.");
  assert.equal(x.state.signed, 1);
  assert.equal(res.domain, "example.com");
  assert.equal(res.payment.transaction, "0xabc");
  assert.equal(res.quote.amountAtomic, "10000");
  assert.equal(res.requestId, "rid123");
  assert.deepEqual(Object.keys(res), ["domain", "tier"]);
  assert.equal(gw.requests[0].headers.get("user-agent"), `agentharbor-js/${VERSION}`);
  assert.equal(gw.requests[0].headers.get("accept"), "application/json");
  assert.deepEqual(client.toJSON(), { baseUrl: BASE, maxPriceUsd: 0.05, address: ACCOUNT.address });
});

test("contract: index.d.ts and ai.d.ts declare every runtime export", () => {
  const indexDts = fs.readFileSync(new URL("../index.d.ts", import.meta.url), "utf8");
  const aiDts = fs.readFileSync(new URL("../ai.d.ts", import.meta.url), "utf8");

  for (const exportedName of Object.keys(sdk)) {
    const declRe = new RegExp(`export\\s+(?:const|function|class)\\s+${exportedName}\\b`);
    assert.match(indexDts, declRe, `index.d.ts missing declaration for ${exportedName}`);
  }
  for (const aiExport of ["TOOL_SPECS", "DOMAIN_DESCRIPTION", "agentHarborTools"]) {
    const declRe = new RegExp(`export\\s+(?:const|function)\\s+${aiExport}\\b`);
    assert.match(aiDts, declRe, `ai.d.ts missing declaration for ${aiExport}`);
  }
  assert.ok(DOMAIN_DESCRIPTION.includes("example.com"));
});

test("contract: buildTools returns structured charged state for AgentHarborError and rethrows bugs", async () => {
  const fakeTool = (def) => def;
  const fakeZ = {
    string: () => ({ describe() { return this; } }),
    object: (shape) => shape,
  };

  const { client: timeoutClient } = setup({
    paid: new Response("<html>edge timeout</html>", { status: 524 }),
  });
  const tools = buildTools(timeoutClient, { tool: fakeTool, z: fakeZ });
  const unknownOut = await tools.agentharbor_enrich.execute({ domain: "example.com" });
  assert.deepEqual(
    { error: unknownOut.error, charged: unknownOut.charged },
    { error: "OutcomeUnknown", charged: null },
  );

  const brokenClient = {
    company: async () => {
      throw new ReferenceError("unexpected internal bug");
    },
  };
  const brokenTools = buildTools(brokenClient, { tool: fakeTool, z: fakeZ }, { include: ["company"] });
  await assert.rejects(brokenTools.agentharbor_company.execute({ domain: "example.com" }), ReferenceError);
});

// ---------------------------------------------------------------------------
// 2. Malformed, hostile, control-byte & prototype-pollution inputs
// ---------------------------------------------------------------------------

test("contract: hostile domains and non-string payloads fail locally before fetch", async () => {
  const { gw, client } = setup();
  const hostile = [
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
    "api.localhost",
    "printer.local",
    "metadata.internal",
    "intranet.corp",
    "10.in-addr.arpa",
    "hidden.onion",
    "a".repeat(64) + ".com",
    ("b".repeat(62) + ".").repeat(5) + "com",
    null,
    undefined,
    true,
    ["example.com"],
    { toString: () => "example.com" },
  ];
  for (const input of hostile) {
    await assert.rejects(
      client.company(/** @type {any} */ (input)),
      (err) => err instanceof InvalidDomain && err.charged === false,
    );
  }
  assert.equal(gw.requests.length, 0);
});

test("contract: prototype-pollution keys in 402 challenge cannot spoof guard fields", () => {
  const rawJson =
    `{"x402Version":2,"accepts":[{"__proto__":{"scheme":"exact","network":"${NETWORK}",` +
    `"asset":"${USDC_BASE}","payTo":"${PAY_TO}","amount":"1000"},"scheme":"upto"}]}`;
  const hdr = Buffer.from(rawJson, "utf8").toString("base64");
  assert.throws(() => checkPaymentRequired(hdr, { maxPriceUsd: 0.05 }), UnsupportedNetwork);
});

test(
  "contract: withMeta preserves colliding response body keys (payment, quote, requestId)",
  {
    todo: "SDK-JS-01: withMeta defines non-enumerable payment/quote/requestId directly on body, clobbering matching JSON payload keys",
  },
  async () => {
    const g = fakeGateway();
    const { client } = setup({
      paid: g.json(
        200,
        { domain: "example.com", payment: "upstream-payment-field", quote: "upstream-quote-field" },
        {
          "PAYMENT-RESPONSE": b64json({ success: true, transaction: "0xabc", network: NETWORK }),
          "X-Request-ID": "rid123",
        },
      ),
    });
    const res = await client.company("example.com");
    const serialized = JSON.parse(JSON.stringify(res));
    assert.equal(serialized.payment, "upstream-payment-field");
    assert.equal(serialized.quote, "upstream-quote-field");
  },
);

// ---------------------------------------------------------------------------
// 3. Auth, Base URL transport safety & budget guard invariants
// ---------------------------------------------------------------------------

test("contract: budget guard blocks untrusted assets/networks and x-payment legacy header marks paid", async () => {
  const g = fakeGateway();
  let calls = 0;
  const legacyFetch = async (input, init) => {
    calls += 1;
    const req = new Request(input, init);
    if (req.headers.has("x-payment")) {
      return g.json(
        200,
        { domain: "example.com", ok: true },
        { "X-Payment-Response": b64json({ transaction: "0xlegacy" }) },
      );
    }
    return g.json(402, {}, { "PAYMENT-REQUIRED": paymentRequired([requirement({ amount: "5000" })]) });
  };
  const customX402 = {
    x402Client: class {
      register() {}
      registerPolicy() {}
    },
    ExactEvmScheme: class {},
    wrapFetchWithPayment: (inner) => async (input, init) => {
      const first = await inner(input, init);
      if (first.status !== 402) return first;
      const retry = new Request(input, init);
      retry.headers.set("x-payment", "legacy-token");
      return inner(retry);
    },
  };
  const client = createAgentHarbor({
    baseUrl: BASE,
    fetch: legacyFetch,
    account: ACCOUNT,
    x402: customX402,
  });
  const res = await client.company("example.com");
  assert.equal(calls, 2);
  assert.equal(res.ok, true);
  assert.equal(res.payment.transaction, "0xlegacy");

  const policy = makePolicy({ maxPriceUsd: 0.05 });
  assert.deepEqual(
    policy(2, [requirement({ asset: SEPOLIA_USDC }), requirement({ network: "eip155:84532" })]),
    [],
  );
});

test("contract: invalid maxPriceUsd types fail fast before any request", () => {
  for (const bad of [-0.001, NaN, Infinity, -Infinity, true, false, "", "   ", {}, []]) {
    assert.throws(() => usdToAtomic(/** @type {any} */ (bad)), TypeError);
    assert.throws(
      () => createAgentHarbor({ baseUrl: BASE, fetch: fakeGateway().fetch, maxPriceUsd: /** @type {any} */ (bad) }),
      TypeError,
    );
  }
});

test(
  "contract: usdToAtomic accepts scientific-notation decimal strings consistently with Python",
  {
    todo: "SDK-JS-02: usdToAtomic('1e-2') throws TypeError whereas Python usd_to_atomic('1e-2') returns 10000",
  },
  () => {
    assert.equal(usdToAtomic("1e-2"), 10000n);
    assert.equal(usdToAtomic("5e-3"), 5000n);
  },
);

test(
  "contract: createAgentHarbor rejects cleartext http:// and credentialed baseUrl values",
  {
    todo: "SDK-JS-03: createAgentHarbor accepts http://, ftp://, and user:pass@ baseUrl values without throwing",
  },
  () => {
    for (const unsafeBase of [
      "http://x402.agentharbor.agency",
      "ftp://x402.agentharbor.agency",
      "https://user:pass@x402.agentharbor.agency",
    ]) {
      assert.throws(
        () => createAgentHarbor({ baseUrl: unsafeBase, fetch: fakeGateway().fetch, account: ACCOUNT }),
        TypeError,
      );
    }
  },
);

// ---------------------------------------------------------------------------
// 4. Oversized payloads, multi-option accepts[] & truncation bounds
// ---------------------------------------------------------------------------

test("contract: oversized error bodies are truncated and never echoed unbounded", async () => {
  const hugeHtml = "<html>" + "X".repeat(6000) + "</html>";
  const { client } = setup({ unpaid: new Response(hugeHtml, { status: 503 }) });
  await assert.rejects(client.company("example.com"), (err) => {
    assert.ok(err instanceof NotCharged);
    assert.equal(err.status, 503);
    assert.equal(err.charged, false);
    assert.equal(typeof err.detail, "string");
    assert.equal(err.detail.length, 500);
    assert.ok(err.message.length <= 360);
    return true;
  });
});

test("contract: multi-option accepts[] honors deterministic refusal priority", () => {
  const accepts = [
    ...Array.from({ length: 30 }, () => requirement({ network: "eip155:1" })),
    requirement({ payTo: OTHER }),
    requirement({ amount: "80000" }),
  ];
  assert.throws(
    () => checkPaymentRequired(paymentRequired(accepts), { maxPriceUsd: 0.05 }),
    (err) => err instanceof PriceTooHigh && err.charged === false && err.quote.amount === "80000",
  );
  assert.throws(() => decodePaymentRequired(b64json([1, 2, 3])), MalformedPaymentRequired);
});

// ---------------------------------------------------------------------------
// 5. Deterministic error shapes & receipt decoding
// ---------------------------------------------------------------------------

test("contract: error hierarchy, Cloudflare 520-527 OutcomeUnknown, and non-JSON paid 200 APIError", async () => {
  for (const Cls of [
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
  ]) {
    assert.ok(Cls.prototype instanceof AgentHarborError, Cls.name);
  }

  for (const status of [520, 522, 524, 527]) {
    const { client } = setup({ paid: new Response("edge timeout", { status }) });
    await assert.rejects(
      client.enrich("example.com"),
      (err) => err instanceof OutcomeUnknown && err.charged === null,
    );
  }

  const { client: nonJsonClient } = setup({ paid: new Response("<html>not json</html>", { status: 200 }) });
  await assert.rejects(
    nonJsonClient.company("example.com"),
    (err) => err instanceof APIError && err.status === 200 && err.charged === true,
  );
});

test(
  "contract: decodePaymentResponse returns null for JSON arrays",
  {
    todo: "SDK-JS-04: decodePaymentResponse returns Array instead of null when PAYMENT-RESPONSE decodes to a JSON array",
  },
  () => {
    assert.equal(decodePaymentResponse(b64json([1, 2, 3])), null);
  },
);

test(
  "contract: catalog() non-JSON 200 throws typed APIError instead of raw SyntaxError",
  {
    todo: "SDK-JS-05: catalog() calls bare JSON.parse on HTTP 200 non-JSON text, throwing SyntaxError instead of APIError",
  },
  async () => {
    const captiveFetch = async () => new Response("<html>captive portal</html>", { status: 200 });
    const client = createAgentHarbor({ baseUrl: BASE, fetch: captiveFetch });
    await assert.rejects(
      client.catalog(),
      (err) => err instanceof APIError && err instanceof AgentHarborError && err.charged === false,
    );
  },
);

// ---------------------------------------------------------------------------
// 6. Version metadata, public-repo hygiene & Python 0.2.0 cross-SDK parity
// ---------------------------------------------------------------------------

test("contract: package.json version, VERSION export, and protocol constants match Python SDK", () => {
  const pkg = JSON.parse(fs.readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  const pyPayment = fs.readFileSync(new URL("../../python/src/agentharbor/payment.py", import.meta.url), "utf8");
  const pyDomain = fs.readFileSync(new URL("../../python/src/agentharbor/domain.py", import.meta.url), "utf8");

  assert.equal(pkg.version, VERSION);
  assert.equal(DEFAULT_BASE_URL, "https://x402.agentharbor.agency");
  assert.equal(NETWORK, "eip155:8453");
  assert.ok(pyPayment.includes(`"${PAY_TO}"`));
  assert.ok(pyPayment.includes(`"${USDC_BASE}"`));
  assert.ok(pyDomain.includes(DOMAIN_PATTERN));
});

test("contract: JS package files contain no leaked secrets or RFC1918 host literals", () => {
  const rfc1918Re = /\b(?:10\.\d{1,3}\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3})\b/;
  const hexKeyRe = /0x[0-9a-fA-F]{64}/;
  for (const rel of ["../src/index.js", "../src/guard.js", "../src/domain.js", "../src/tools.js", "../src/errors.js"]) {
    const content = fs.readFileSync(new URL(rel, import.meta.url), "utf8");
    assert.ok(!rfc1918Re.test(content), `RFC1918 IP literal found in ${rel}`);
    assert.ok(!hexKeyRe.test(content), `64-hex key literal found in ${rel}`);
  }
});

test(
  "contract: JS client and TOOL_SPECS reach parity with Python 0.2.0 public-data routes",
  {
    todo: "SDK-JS-06: JS 0.1.1 exposes 5 website routes/tools and lacks InvalidInput + 5 public-data routes in Python 0.2.0",
  },
  () => {
    const { client } = setup();
    for (const method of ["domainVerify", "secCompany", "recalls", "packageCheck", "pdfExtract"]) {
      assert.equal(typeof /** @type {any} */ (client)[method], "function", `Missing client.${method}()`);
    }
    assert.ok("InvalidInput" in sdk, "Missing exported InvalidInput error class");
    assert.ok(TOOL_SPECS.some((s) => s.name === "agentharbor_domain_verify"));
  },
);
