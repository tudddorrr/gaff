import type * as Y from 'yjs'
import type { UserId } from '../db/ids.ts'

export const CHAT = 'chat'

// One line a person or an agent wrote in the room. It never changes once written.
export type ChatEntry = {
  authorId: UserId
  agent: boolean
  text: string
}

function parse(raw: unknown): ChatEntry | null {
  if (typeof raw !== 'string') {
    return null
  }

  try {
    const value = JSON.parse(raw) as Partial<ChatEntry>

    if (typeof value.authorId !== 'string' || typeof value.text !== 'string') {
      return null
    }

    return { authorId: value.authorId as UserId, agent: value.agent === true, text: value.text }
  } catch {
    return null
  }
}

export function readChat(doc: Y.Doc): ChatEntry[] {
  const entries: ChatEntry[] = []

  for (const raw of doc.getArray<string>(CHAT).toArray()) {
    const entry = parse(raw)

    if (entry !== null) {
      entries.push(entry)
    }
  }

  return entries
}

// The entry is one string, so the array is append-only and two writers never edit one line.
export function appendChat(doc: Y.Doc, entry: ChatEntry): void {
  doc.getArray<string>(CHAT).push([JSON.stringify(entry)])
}
