'use strict'

const { NativeMemory } = require('../index.js')

function safeInteger(value, field, { nonNegative = false } = {}) {
  if (!Number.isSafeInteger(value) || (nonNegative && value < 0)) {
    throw new TypeError(`${field} must be ${nonNegative ? 'a non-negative ' : ''}safe integer`)
  }
  return value
}

function normalizeFact(fact) {
  return {
    id: fact.id,
    source: fact.source,
    relation: fact.relation,
    target: fact.target,
    valid_from: safeInteger(fact.validFrom, `${fact.id}.validFrom`),
    ...(fact.validUntil == null ? {} : {
      valid_until: safeInteger(fact.validUntil, `${fact.id}.validUntil`)
    }),
    observed_at: safeInteger(fact.observedAt ?? fact.recordedAt, `${fact.id}.observedAt`),
    recorded_at: safeInteger(fact.recordedAt, `${fact.id}.recordedAt`),
    agent_id: fact.agentId,
    session_id: fact.sessionId,
    confidence: fact.confidence ?? 10_000,
    evidence: fact.evidence,
    ...(fact.supersedes == null ? {} : { supersedes: fact.supersedes })
  }
}

function denormalizeFact(fact) {
  return {
    id: fact.id,
    source: fact.source,
    relation: fact.relation,
    target: fact.target,
    validFrom: fact.valid_from,
    ...(fact.valid_until == null ? {} : { validUntil: fact.valid_until }),
    observedAt: fact.observed_at,
    recordedAt: fact.recorded_at,
    agentId: fact.agent_id,
    sessionId: fact.session_id,
    confidence: fact.confidence,
    evidence: fact.evidence,
    ...(fact.supersedes == null ? {} : { supersedes: fact.supersedes })
  }
}

function denormalizeView(view) {
  return { nodes: view.nodes, facts: view.facts.map(denormalizeFact) }
}

function denormalizeReceipt(receipt) {
  return Object.fromEntries(Object.entries(receipt).map(([key, value]) => [
    key.replace(/_([a-z])/g, (_, letter) => letter.toUpperCase()),
    value
  ]))
}

class Memory {
  constructor(input) {
    const wire = {
      nodes: input.nodes,
      facts: input.facts.map(normalizeFact),
      knownAt: safeInteger(input.knownAt, 'knownAt'),
      sourcePosition: input.sourcePosition == null
        ? undefined
        : safeInteger(input.sourcePosition, 'sourcePosition', { nonNegative: true })
    }
    this._native = new NativeMemory(JSON.stringify(wire))
  }

  get nodeCount() {
    return this._native.nodeCount
  }

  get factCount() {
    return this._native.factCount
  }

  view(validAt, knownAt) {
    return denormalizeView(JSON.parse(this._native.viewJson(
      safeInteger(validAt, 'validAt'),
      safeInteger(knownAt, 'knownAt')
    )))
  }

  graph(validAt, knownAt) {
    return JSON.parse(this._native.graphJson(
      safeInteger(validAt, 'validAt'),
      safeInteger(knownAt, 'knownAt')
    ))
  }

  compileContext(request) {
    const normalized = {
      ...request,
      validAt: safeInteger(request.validAt, 'validAt'),
      knownAt: safeInteger(request.knownAt, 'knownAt'),
      tokenBudget: safeInteger(request.tokenBudget, 'tokenBudget', { nonNegative: true }),
      ...(request.maxDepth == null ? {} : {
        maxDepth: safeInteger(request.maxDepth, 'maxDepth', { nonNegative: true })
      })
    }
    const bundle = JSON.parse(this._native.compileContextJson(JSON.stringify(normalized)))
    return {
      view: denormalizeView(bundle.view),
      graph: bundle.graph,
      receipt: denormalizeReceipt(bundle.receipt)
    }
  }
}

module.exports = { Memory }
