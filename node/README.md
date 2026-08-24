# weavatrix-memory

Native Node.js and Bun bindings for the Rust `weavatrix-memory` engine. The package keeps bitemporal validity, evidence, deterministic graph projection, and hard context budgets in Rust; JavaScript receives a small typed API.

```js
const { Memory } = require('weavatrix-memory')

const memory = new Memory({ nodes, facts, knownAt: Date.now() * 1_000 })
const context = memory.compileContext({
  seeds: ['task:42'],
  validAt: Date.now() * 1_000,
  knownAt: Date.now() * 1_000,
  tokenBudget: 8_000,
  maxDepth: 2
})
```

The same npm package targets Node.js 18+ and Bun 1.4+. Native binaries are built for Windows, macOS, and glibc Linux on x64 and arm64. Unix timestamps are integer microseconds and must remain within JavaScript's safe integer range.

See the repository benchmark report before making performance comparisons: memory products differ in retrieval quality, persistence, embedding, model, and network work, so the package does not present unrelated end-to-end systems as interchangeable timing targets.
