export interface MemoryNode {
  id: string
  kind: string
  label: string
  repository?: string
  branch?: string
  attributes?: Record<string, string>
}

export interface Evidence {
  kind: string
  source: string
  locator?: string
  digest?: string
}

export interface MemoryFact {
  id: string
  source: string
  relation: string
  target: string
  validFrom: number
  validUntil?: number
  observedAt?: number
  recordedAt: number
  agentId: string
  sessionId: string
  confidence?: number
  evidence: Evidence[]
  supersedes?: string
}

export interface MemoryInput {
  nodes: MemoryNode[]
  facts: MemoryFact[]
  knownAt: number
  sourcePosition?: number
}

export interface ContextRequest {
  seeds: string[]
  validAt: number
  knownAt: number
  tokenBudget: number
  maxDepth?: number
  relations?: string[]
  repositories?: string[]
  branches?: string[]
}

export interface ContextReceipt {
  validAt: number
  knownAt: number
  sourcePosition?: number
  estimator: string
  tokenBudget: number
  estimatedTokens: number
  examinedFacts: number
  selectedFacts: number
  omittedByBudget: number
  excludedByScope: number
}

export interface MemoryView { nodes: MemoryNode[]; facts: MemoryFact[] }
export interface ContextBundle {
  view: MemoryView
  graph: Record<string, unknown>
  receipt: ContextReceipt
}

export declare class Memory {
  constructor(input: MemoryInput)
  readonly nodeCount: number
  readonly factCount: number
  view(validAt: number, knownAt: number): MemoryView
  graph(validAt: number, knownAt: number): Record<string, unknown>
  compileContext(request: ContextRequest): ContextBundle
}
