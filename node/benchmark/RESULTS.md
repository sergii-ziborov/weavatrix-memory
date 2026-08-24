# Node.js and Bun benchmark snapshot

Measured on 2026-08-24 on Windows x64 with a 10,000-node / 9,999-edge directed chain. Both sides return the same five sorted node IDs for a depth-two neighborhood. Values are medians after two warm-up rounds and execution order alternates per round.

| Runtime | Weavatrix context | Graphology topology | Narrow-query result |
| --- | ---: | ---: | ---: |
| Node 24.15.0 | 0.160 ms | 0.009 ms | Graphology 17.06x faster |
| Bun 1.4.0 | 0.188 ms | 0.028 ms | Graphology 6.71x faster |

This row is deliberately not presented as an equal full-product benchmark. Graphology performs only the overlapping topology query. Weavatrix additionally applies valid-time and known-time filtering, checks scope and relations, enforces a hard token budget, selects evidence-carrying facts, materializes the provenance graph and receipt, crosses Node-API, serializes JSON, and converts the public JS result to camelCase.

There is no honest zero-network npm substitute for that complete deterministic contract among the products reviewed. LLM/embedding-backed memory systems add model quality, network, storage, and retrieval variables, so timing them as if they returned the same result would be misleading. The Rust repository separately keeps equal-topology comparisons with `agentic-memory` for the overlapping projection and context kernels.

Reproduce from `node/`:

```console
npm ci
npm run build
npm run bench
bun run benchmark/context.mjs
```
