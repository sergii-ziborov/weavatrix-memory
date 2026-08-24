import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { performance } from 'node:perf_hooks'
import Graph from 'graphology'

const require = createRequire(import.meta.url)
const { Memory } = require('../lib/index.js')
const count = Number(process.env.WEAVATRIX_BENCH_NODES ?? 10_000)
const rounds = Number(process.env.WEAVATRIX_BENCH_ROUNDS ?? 11)
const nodes = Array.from({ length: count }, (_, index) => ({
  id: `node:${index}`, kind: 'symbol', label: `Symbol ${index}`
}))
const facts = []
for (let index = 0; index < count - 1; index++) {
  facts.push({
    id: `fact:${index}`, source: `node:${index}`, relation: 'depends_on', target: `node:${index + 1}`,
    validFrom: 1, recordedAt: 1, agentId: 'agent:bench', sessionId: 'session:bench',
    evidence: [{ kind: 'benchmark', source: 'fixture' }]
  })
}
const memory = new Memory({ nodes, facts, knownAt: 1 })
const graph = new Graph({ type: 'directed' })
for (const node of nodes) graph.addNode(node.id)
for (const fact of facts) graph.addDirectedEdgeWithKey(fact.id, fact.source, fact.target)

function graphologyDepth2(seed) {
  const seen = new Set([seed])
  let frontier = [seed]
  for (let depth = 0; depth < 2; depth++) {
    const next = []
    for (const id of frontier) {
      graph.forEachNeighbor(id, (other) => {
        if (!seen.has(other)) { seen.add(other); next.push(other) }
      })
    }
    frontier = next
  }
  return [...seen].sort()
}

function median(values) {
  values.sort((a, b) => a - b)
  return values[Math.floor(values.length / 2)]
}

const seed = `node:${Math.floor(count / 2)}`
const nativeSamples = []
const graphologySamples = []
let nativeIds
let graphologyIds
for (let round = 0; round < rounds + 2; round++) {
  const nativeRun = () => {
    const started = performance.now()
    nativeIds = memory.compileContext({
      seeds: [seed], validAt: 1, knownAt: 1, tokenBudget: 100_000, maxDepth: 2
    }).view.nodes.map((node) => node.id).sort()
    return performance.now() - started
  }
  const graphologyRun = () => {
    const started = performance.now()
    graphologyIds = graphologyDepth2(seed)
    return performance.now() - started
  }
  let nativeElapsed
  let graphologyElapsed
  if (round % 2 === 0) {
    nativeElapsed = nativeRun()
    graphologyElapsed = graphologyRun()
  } else {
    graphologyElapsed = graphologyRun()
    nativeElapsed = nativeRun()
  }
  if (round >= 2) { nativeSamples.push(nativeElapsed); graphologySamples.push(graphologyElapsed) }
}
assert.deepEqual(nativeIds, graphologyIds)
const nativeMs = median(nativeSamples)
const graphologyMs = median(graphologySamples)
console.log(JSON.stringify({
  runtime: typeof Bun === 'undefined' ? `node ${process.version}` : `bun ${Bun.version}`,
  workload: 'depth-2 neighborhood node ids on a directed chain', nodes: count, edges: facts.length,
  outputNodes: nativeIds.length, rounds, weavatrixMs: nativeMs, graphologyMs,
  ratioGraphologyOverWeavatrix: graphologyMs / nativeMs,
  caveat: 'Graphology measures the overlapping topology query only; Weavatrix also filters temporal evidence, enforces a token budget, materializes provenance, and serializes the bundle.'
}, null, 2))
