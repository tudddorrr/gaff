import { jsonSchema, tool } from 'ai'
import type { RunContext } from './context.ts'

const MAX_STATUS = 30
const DONE = /^(done|finished|complete|completed|ready|all done|all set|that's it)\b/i

const STATUS = jsonSchema<{ status: string }>({
  type: 'object',
  properties: {
    status: {
      type: 'string',
      description:
        'A few plain words in present tense about what you are doing or looking into, high level, like "Checking the backlog". No links, secrets, or long detail.',
    },
  },
  required: ['status'],
  additionalProperties: false,
})

export function isDoneStatus(text: string): boolean {
  return DONE.test(text)
}

export function cleanStatus(raw: string): string | null {
  const text = raw
    .replaceAll(/\s+/g, ' ')
    .trim()
    .replaceAll(/[.…]+$/g, '')
    .trim()

  return text === '' ? null : text
}

export function readStatus(raw: string): { ok: true; text: string } | { ok: false; said: string } {
  const text = cleanStatus(raw)

  if (text === null) {
    return { ok: false, said: 'A status needs a few words.' }
  }

  if (isDoneStatus(text)) {
    return {
      ok: false,
      said: 'Do not set a status for being done. Set it to what you are doing now; your chat reply says when you are finished.',
    }
  }

  if (text.length > MAX_STATUS) {
    return {
      ok: false,
      said: `Keep the status under ${MAX_STATUS} characters, a complete phrase that reads on its own.`,
    }
  }

  return { ok: true, text }
}

export function statusTool(run: RunContext) {
  return {
    set_status: tool({
      description:
        'Set the short status line the person watching sees. Always call this before every other tool call and whenever you move to a new activity, so the status names the work you are about to do. Write a complete phrase that reads on its own, under 30 characters, in present tense, high level, like "Checking the backlog" or "Writing the summary". Do not set a status for being done; your chat reply says that. No links, secrets, or long detail.',
      inputSchema: STATUS,
      execute: async ({ status }) => {
        const read = readStatus(status)

        if (!read.ok) {
          return read.said
        }

        await run.status(read.text)

        return 'Status set.'
      },
    }),
  }
}
