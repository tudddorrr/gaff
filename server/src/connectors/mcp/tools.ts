import type { EntityManager } from '@mikro-orm/sql'
import { z } from 'zod'
import type { UserId } from '../../db/ids.ts'
import type { JsonObject } from '../../json.ts'
import type { Source } from '../sources.ts'
import type { Row } from './row.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { isObj, parseJson, str } from '../../json.ts'
import { statusOf, withClient } from './client.ts'

export type Tool = {
  name: string
  description?: string
  inputSchema?: JsonObject
  annotations?: { readOnlyHint?: boolean; destructiveHint?: boolean }
}

export type Ref = { source: Source; externalId: string }

type Called =
  | { ok: true; text: string; value: unknown }
  | { ok: false; status: number; said: string }

const ToolSchema = z.object({
  name: z.string().min(1),
  description: z.string().optional(),
  inputSchema: z.record(z.string(), z.json()).optional(),
  annotations: z
    .object({ readOnlyHint: z.boolean().optional(), destructiveHint: z.boolean().optional() })
    .optional(),
})

function toolOf(value: unknown): Tool | null {
  const held = ToolSchema.safeParse(value)

  return held.success ? held.data : null
}

// The tools a server lists, or null when it did not answer.
export async function listTools(em: EntityManager, row: Row): Promise<Array<Tool> | null> {
  try {
    return await withClient(em, row, async (client) => {
      const answer = await client.listTools()

      return answer.tools.map(toolOf).filter((one): one is Tool => one !== null)
    })
  } catch {
    return null
  }
}

const WRITES = /write|create|update|delete|archive|move|add|remove|send|set|post|put|patch/i

// A connector reads, so a tool that writes or says it is destructive never reaches the model.
export function isReadTool(tool: Tool): boolean {
  if (tool.annotations?.destructiveHint === true) {
    return false
  }

  if (tool.annotations?.readOnlyHint !== undefined) {
    return tool.annotations.readOnlyHint
  }

  return !WRITES.test(tool.name)
}

// Runs one tool call against the server and hands back what it answered.
export async function callTool({
  em,
  row,
  tool,
  args,
}: {
  em: EntityManager
  row: Row
  tool: string
  args: JsonObject
}): Promise<Called> {
  try {
    return await withClient(em, row, async (client) => {
      const result = await client.callTool({ name: tool, arguments: args })
      const text = (result.content ?? [])
        .map((one) => str(isObj(one) ? one.text : ''))
        .filter((one) => one !== '')
        .join('\n')

      if (result.isError === true) {
        return { ok: false, status: 200, said: text || 'the server turned the call down' }
      }

      const value =
        result.structuredContent !== undefined ? result.structuredContent : parseJson(text)
      const answer = text === '' && value !== undefined ? JSON.stringify(value) : text

      return { ok: true, text: answer, value: value === undefined ? text : value }
    })
  } catch (error) {
    return {
      ok: false,
      status: statusOf(error),
      said: error instanceof Error ? error.message : '',
    }
  }
}

// A url anywhere in a result, at the shallowest depth it appears, because a citation prefers the
// page a person can open.
function urlIn(value: unknown): string | null {
  if (Array.isArray(value)) {
    for (const one of value) {
      const found = urlIn(one)

      if (found !== null) {
        return found
      }
    }

    return null
  }

  if (!isObj(value)) {
    return null
  }

  for (const key of ['url', 'shortUrl', 'link', 'htmlUrl', 'webUrl', 'permalink']) {
    const held = value[key]

    if (typeof held === 'string' && /^https?:\/\//i.test(held)) {
      return held
    }
  }

  for (const held of Object.values(value)) {
    const found = urlIn(held)

    if (found !== null) {
      return found
    }
  }

  return null
}

// An id when no url stands in the result. An id that is neither a url nor a Trello short link earns
// no citation, so the block stays uncited rather than carrying a made-up address.
export function refOf(value: unknown): string | null {
  if (typeof value === 'string') {
    return /https?:\/\/[^\s"'<>]+/i.exec(value)?.[0] ?? null
  }

  const url = urlIn(value)

  if (url !== null) {
    return url
  }

  if (!isObj(value)) {
    return null
  }

  for (const key of ['id', 'shortLink', 'shortId', 'key']) {
    const held = value[key]

    if (typeof held === 'string' && held !== '') {
      return held
    }
  }

  return null
}

export function connectorsOf(em: EntityManager, owner: UserId): Promise<Array<Connector>> {
  return em.fork().find(Connector, { ownerId: owner }, { orderBy: { createdAt: 'asc' } })
}
