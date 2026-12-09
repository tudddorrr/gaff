import type * as Y from 'yjs'
import type { AgentRunId, UserId } from '../db/ids.ts'
import { asId } from '../db/ids.ts'

export const LOCKS = 'locks'

// The room holds one document, so one key claims the whole document.
const RUN = 'run'

// A run that dies leaves its claim behind, and this is when the next ask may take it.
export const LOCK_MS = 5 * 60 * 1000

export type Held = {
  runId: AgentRunId
  ownerId: UserId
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

// A run only clears its own claim, so a late finish cannot free the run after it.
export function release(doc: Y.Doc, runId: AgentRunId): void {
  const locks = doc.getMap<string>(LOCKS)

  if (parse(locks.get(RUN))?.runId === runId) {
    locks.delete(RUN)
  }
}
