import type { LanguageModelUsage } from 'ai'
import { appendFile, mkdir } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { DATA_DIR } from '../env.ts'

// One line per finished run, so a step or token budget can be picked from what runs cost.
const FILE = join(DATA_DIR, 'usage.jsonl')

export type Outcome = 'answered' | 'wrapped' | 'silent' | 'failed'

export type Usage = {
  at: string
  run: string
  document: string
  agent: string
  provider: string
  model: string
  effort: string | null
  outcome: Outcome
  steps: number
  inputTokens: number
  cachedTokens: number
  outputTokens: number
  reasoningTokens: number
  ms: number
}

// What a run has spent so far, added step by step so a run that fails keeps its partial count.
export type Tally = {
  steps: number
  inputTokens: number
  cachedTokens: number
  outputTokens: number
  reasoningTokens: number
}

export function emptyTally(): Tally {
  return { steps: 0, inputTokens: 0, cachedTokens: 0, outputTokens: 0, reasoningTokens: 0 }
}

export function count(tally: Tally, usage: LanguageModelUsage | undefined): void {
  tally.steps += 1
  tally.inputTokens += usage?.inputTokens ?? 0
  tally.cachedTokens += usage?.inputTokenDetails?.cacheReadTokens ?? 0
  tally.outputTokens += usage?.outputTokens ?? 0
  tally.reasoningTokens += usage?.outputTokenDetails?.reasoningTokens ?? 0
}

export async function logUsage(entry: Usage): Promise<void> {
  try {
    await mkdir(dirname(FILE), { recursive: true })
    await appendFile(FILE, `${JSON.stringify(entry)}\n`)
  } catch (error) {
    // A log that cannot be written loses only the line, never the run.
    console.error('gaff: could not write the usage log', error)
  }
}
