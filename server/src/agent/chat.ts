import type { Doc } from 'yjs'
import { z } from 'zod'
import type { UserId } from '../db/ids.ts'
import { asId } from '../db/ids.ts'
import { parseJson } from '../json.ts'

export const CHAT = 'chat'

// One line a person or an agent wrote in the room. It never changes once written.
export type ChatEntry = {
  authorId: UserId
  agent: boolean
  text: string
}

const ChatEntrySchema = z.object({
  authorId: z.string(),
  agent: z.boolean().optional(),
  text: z.string(),
})

function parse(raw: unknown): ChatEntry | null {
  if (typeof raw !== 'string') {
    return null
  }

  const value = ChatEntrySchema.safeParse(parseJson(raw))

  if (!value.success) {
    return null
  }

  try {
    return {
      authorId: asId<'User'>(value.data.authorId),
      agent: value.data.agent === true,
      text: value.data.text,
    }
  } catch {
    return null
  }
}

export function readChat(doc: Doc): Array<ChatEntry> {
  const entries: Array<ChatEntry> = []

  for (const raw of doc.getArray<string>(CHAT).toArray()) {
    const entry = parse(raw)

    if (entry !== null) {
      entries.push(entry)
    }
  }

  return entries
}

// The entry is one string, so the array is append-only and two writers never edit one line.
export function appendChat(doc: Doc, entry: ChatEntry): void {
  doc.getArray<string>(CHAT).push([JSON.stringify(entry)])
}
