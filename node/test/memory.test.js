'use strict'

const assert = require('node:assert/strict')
const test = require('node:test')
const { Memory } = require('../lib/index.js')

function fixture() {
  return new Memory({
    knownAt: 20,
    sourcePosition: 2,
    nodes: [
      { id: 'task:1', kind: 'task', label: 'Fix query', repository: 'app' },
      { id: 'file:1', kind: 'file', label: 'query.js', repository: 'app' },
      { id: 'test:1', kind: 'test', label: 'query.test.js', repository: 'app' }
    ],
    facts: [
      {
        id: 'fact:1', source: 'task:1', relation: 'depends_on', target: 'file:1',
        validFrom: 10, recordedAt: 12, agentId: 'agent:1', sessionId: 'session:1',
        evidence: [{ kind: 'test', source: 'suite', locator: 'query.test.js:10' }]
      },
      {
        id: 'fact:2', source: 'file:1', relation: 'tested_by', target: 'test:1',
        validFrom: 15, recordedAt: 18, agentId: 'agent:1', sessionId: 'session:1',
        evidence: [{ kind: 'test', source: 'suite' }]
      }
    ]
  })
}

test('materializes bitemporal views', () => {
  const memory = fixture()
  assert.equal(memory.nodeCount, 3)
  assert.equal(memory.factCount, 2)
  assert.deepEqual(memory.view(14, 20).facts.map((fact) => fact.id), ['fact:1'])
  assert.deepEqual(memory.view(20, 20).facts.map((fact) => fact.id), ['fact:1', 'fact:2'])
})

test('compiles bounded evidence context and graph', () => {
  const bundle = fixture().compileContext({
    seeds: ['task:1'], validAt: 20, knownAt: 20, tokenBudget: 2_000, maxDepth: 2
  })
  assert.deepEqual(bundle.view.nodes.map((node) => node.id), ['file:1', 'task:1', 'test:1'])
  assert.equal(bundle.view.facts.length, 2)
  assert.equal(bundle.receipt.selectedFacts, 2)
  assert.equal(bundle.graph.nodes.length, 3)
  assert.equal(bundle.graph.edges.length, 2)
})

test('rejects timestamps outside JavaScript safe integers', () => {
  assert.throws(() => fixture().view(Number.MAX_SAFE_INTEGER + 1, 20), /safe integer/)
})
