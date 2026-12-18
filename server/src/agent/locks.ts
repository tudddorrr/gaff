import type * as Y from 'yjs'
import type { AgentRunId, UserId } from '../db/ids.ts'
import { asId } from '../db/ids.ts'

export const LOCKS = 'locks'

// The room holds one document, so one key claims the whole document.
const RUN = 'run'
// The blocks a run claims while it edits them, as a JSON array on the locks map.
const CLAIMS = 'claims'

// A run that dies leaves its claim behind, and this is when the next ask may take it.
export const LOCK_MS = 5 * 60 * 1000

export type Held = {
  runId: AgentRunId
  ownerId: UserId
  until: number
}

export type BlockClaim = {
  runId: AgentRunId
  ownerId: UserId
  blocks: string[]
  until: number
}

function parse(raw: string | undefined): Held | null {
  if (raw === undefined) {
    return null
  }

  try {
    const held = JSON.parse(raw) as Record<string, unknown>

    // The claim comes back out of the room, so an id counts only when it is one.
    return {
      runId: asId<'AgentRun'>(String(held.runId)),
      ownerId: asId<'User'>(String(held.ownerId)),
      until: Number(held.until),
    }
  } catch {
    return null
  }
}

// Takes the claim when nothing holds it, or when the holder let its expiry pass.
export function claim(doc: Y.Doc, held: Held): boolean {
  const locks = doc.getMap<string>(LOCKS)
  const current = parse(locks.get(RUN))

  if (current !== null && current.until > Date.now()) {
    return false
  }

  locks.set(RUN, JSON.stringify(held))

  return true
}

function parseClaims(raw: string | undefined): BlockClaim[] {
  if (raw === undefined) {
    return []
  }

  try {
    const value = JSON.parse(raw) as unknown

    if (!Array.isArray(value)) {
      return []
    }

    return value.flatMap((item) => {
      if (typeof item !== 'object' || item === null) return []

      const held = item as Record<string, unknown>
      const blocks = Array.isArray(held.blocks)
        ? held.blocks.filter((id) => typeof id === 'string')
        : []

      if (blocks.length === 0) return []

      return [
        {
          runId: asId<'AgentRun'>(String(held.runId)),
          ownerId: asId<'User'>(String(held.ownerId)),
          blocks: blocks as string[],
          until: Number(held.until),
        },
      ]
    })
  } catch {
    return []
  }
}

// Every live block claim, with expired claims dropped.
export function claimsOf(doc: Y.Doc): BlockClaim[] {
  const raw = doc.getMap<string>(LOCKS).get(CLAIMS)
  const now = Date.now()

  return parseClaims(raw).filter((held) => held.until > now)
}

function writeClaims(doc: Y.Doc, claims: BlockClaim[]): void {
  const locks = doc.getMap<string>(LOCKS)

  if (claims.length === 0) {
    locks.delete(CLAIMS)
  } else {
    locks.set(CLAIMS, JSON.stringify(claims))
  }
}

// Claims blocks for a run unless another run already holds one of them.
export function lockBlocks(
  doc: Y.Doc,
  held: Omit<BlockClaim, 'until'> & { until: number },
): { ok: true } | { conflict: BlockClaim } {
  const claims = claimsOf(doc)
  const want = new Set(held.blocks)
  const conflict = claims.find(
    (other) => other.runId !== held.runId && other.blocks.some((id) => want.has(id)),
  )

  if (conflict !== undefined) {
    return { conflict }
  }

  const mine = claims.find((other) => other.runId === held.runId)

  if (mine === undefined) {
    claims.push({ ...held, blocks: [...want] })
  } else {
    mine.blocks = [...new Set([...mine.blocks, ...want])]
    mine.until = held.until
  }

  writeClaims(doc, claims)

  return { ok: true }
}

// Extends this run's claims so a live run keeps them while it works.
export function touchClaims(doc: Y.Doc, runId: AgentRunId, until: number): void {
  const claims = claimsOf(doc)
  let changed = false

  for (const held of claims) {
    if (held.runId === runId) {
      held.until = until
      changed = true
    }
  }

  if (changed) writeClaims(doc, claims)
}

// Releases a run's claims for the given blocks, or every claim of the run when blocks is null.
export function unlockBlocks(doc: Y.Doc, runId: AgentRunId, blocks: string[] | null): number {
  const claims = claimsOf(doc)
  let released = 0

  for (const held of claims) {
    if (held.runId !== runId) continue

    const before = held.blocks.length

    if (blocks === null) {
      held.blocks = []
    } else {
      const drop = new Set(blocks)
      held.blocks = held.blocks.filter((id) => !drop.has(id))
    }

    released += before - held.blocks.length
  }

  writeClaims(
    doc,
    claims.filter((held) => held.blocks.length > 0),
  )

  return released
}

// A block rewritten or removed in a locked range moves the run's own claim with it.
export function moveClaims(
  doc: Y.Doc,
  runId: AgentRunId,
  removed: string[],
  added: { anchor: string | null; blocks: string[] },
): void {
  const claims = claimsOf(doc)

  if (claims.length === 0) return

  let changed = false

  for (const held of claims) {
    if (held.runId !== runId) continue

    const drop = new Set(removed)
    const kept = held.blocks.filter((id) => !drop.has(id))
    const touched =
      kept.length !== held.blocks.length ||
      (added.anchor !== null && held.blocks.includes(added.anchor))

    if (!touched) continue

    let next = kept

    if (added.anchor === null) {
      next = [...new Set([...kept, ...added.blocks])]
    } else if (held.blocks.includes(added.anchor)) {
      next = [...new Set([...kept, ...added.blocks])]
    }

    if (next.length !== held.blocks.length || next.some((id) => !held.blocks.includes(id))) {
      held.blocks = next
      changed = true
    }
  }

  if (changed) {
    writeClaims(
      doc,
      claims.filter((held) => held.blocks.length > 0),
    )
  }
}

// A run only clears its own claim and claims, so a late finish cannot free the run after it.
export function release(doc: Y.Doc, runId: AgentRunId): void {
  const locks = doc.getMap<string>(LOCKS)

  if (parse(locks.get(RUN))?.runId === runId) {
    locks.delete(RUN)
  }

  unlockBlocks(doc, runId, null)
}
