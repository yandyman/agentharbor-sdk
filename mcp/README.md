# Using Agent Harbor from agents

## 1. Hosted `SKILL.md` (coding agents & frameworks)

The gateway serves a live skill file that coding agents and agent frameworks can install or read:

**https://x402.agentharbor.agency/SKILL.md** (also at `/.well-known/skill.md`)

It is generated from the same constants as the gateway's 402 challenges, so its prices, network
and payee always match what you will be quoted. It tells an agent when to use each enabled route
(`/company`, `/scrape`, `/enrich`, `/audit`, `/ai-crawlers`, and any live public-data routes listed in
[`/catalog`](https://x402.agentharbor.agency/catalog)), how payment works (x402 v2, scheme `exact`,
USDC on Base mainnet `eip155:8453`, payTo `0x840C829530DF7B4CCF700Fa3A0060cF2C80b014e`), and how to
treat the `content_safety` field.

## 2. Remote Streamable HTTP MCP endpoint (`/mcp`)

The gateway exposes a stateless Streamable HTTP MCP endpoint at:

**`POST https://x402.agentharbor.agency/mcp`**

- **Supported MCP protocol revisions:** `2026-07-28` (`server/discover`, `tools/list`, `tools/call`)
  as well as `2025-11-25` and `2025-03-26` (`initialize`, `tools/list`, `tools/call`).
- **Discovery is free:** `server/discover`, `initialize`, and `tools/list` require no payment and
  list every currently enabled route with its price and JSON input schema.
- **Tool execution (`tools/call`):** Uses the same x402 flow as the REST endpoints — an unpaid
  `tools/call` returns HTTP `402` with a `PAYMENT-REQUIRED` header; retrying with a signed x402
  payment header executes the tool and settles only after a successful response.

## 3. Payment & integration options

An agent calling paid routes needs an x402 payment signer or SDK wrapper:

- **Python / JavaScript code-running agents:** install this repository's Python
  (`pip install "agentharbor[x402]"`) or JavaScript
  (`npm install agentharbor @x402/fetch @x402/evm viem`) package. Both enforce a per-call budget and
  refuse quotes that pay anyone other than Agent Harbor before signing.
- **LangChain / Vercel AI SDK agents:** use `agentharbor.langchain.get_tools()` or `agentharbor/ai`'s
  `agentHarborTools()` (see [`python/README.md`](../python/README.md) and [`js/README.md`](../js/README.md)).
- **Agents with a native x402 wallet or HTTP/MCP client:** call the REST routes or `POST /mcp`
  directly, inspect the quoted `amount` (6-decimal USDC atomic units), `payTo`, and `network` on the
  HTTP `402` challenge, and retry with the signed payment header.

Machine-readable references:
[`/catalog`](https://x402.agentharbor.agency/catalog) ·
[`/llms.txt`](https://x402.agentharbor.agency/llms.txt) ·
[`/openapi.json`](https://x402.agentharbor.agency/openapi.json) ·
[`/.well-known/x402`](https://x402.agentharbor.agency/.well-known/x402) ·
[`/.well-known/agent-card.json`](https://x402.agentharbor.agency/.well-known/agent-card.json).
