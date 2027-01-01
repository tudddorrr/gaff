import type { EntityManager } from '@mikro-orm/sql'
import type { Server } from 'node:http'
import { HocuspocusProvider } from '@hocuspocus/provider'
import { Doc } from 'yjs'
import type { DocumentId, UserId } from '../src/db/ids.ts'
import type { JsonObject } from '../src/json.ts'
import { Document } from '../src/db/entities/Document.ts'
import { newId } from '../src/db/ids.ts'
import { isObj, parseJson } from '../src/json.ts'
import { readBlocks, toMarkdown } from '../src/sync/blocks.ts'
import { token } from '../src/sync/token.ts'

export const WAIT_MS = 10_000
export const PATIENCE_MS = 20

export const sleep = (ms: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, ms)
  })

export async function waitFor(
  what: string,
  check: () => boolean | Promise<boolean>,
  waitMs = WAIT_MS,
) {
  const deadline = Date.now() + waitMs

  while (Date.now() < deadline) {
    if (await check()) {
      return
    }

    await sleep(PATIENCE_MS)
  }

  throw new Error(`timed out waiting for ${what}`)
}

export type Answer = { status: number; body: JsonObject }

export function portOf(server: Server): number {
  const address = server.address()

  if (address === null || typeof address === 'string') {
    throw new Error('the server is not listening')
  }

  return address.port
}

export function client(app: { url: string }) {
  return async function call(method: string, path: string, payload?: unknown): Promise<Answer> {
    const response = await fetch(`${app.url}${path}`, {
      method,
      headers: payload === undefined ? {} : { 'content-type': 'application/json' },
      body: payload === undefined ? undefined : JSON.stringify(payload),
    })
    const raw = await response.text()
    const parsed = parseJson(raw)

    return {
      status: response.status,
      body: raw === '' || !isObj(parsed) ? {} : parsed,
    }
  }
}

export async function seedDocument(
  em: EntityManager,
  fields: { id?: DocumentId; title?: string; ownerId?: UserId } = {},
): Promise<DocumentId> {
  const id = fields.id ?? newId<'Document'>()
  const now = new Date()

  await em.fork().insert(Document, {
    id,
    title: fields.title ?? 'Sync spike',
    position: 1,
    ownerId: fields.ownerId ?? newId<'User'>(),
    createdAt: now,
    updatedAt: now,
  })

  return id
}

export type Replica = {
  provider: HocuspocusProvider
  doc: Doc
  markdown: () => string
  close: () => void
}

export function replica(app: { url: string }, document: string, actor: string): Replica {
  const doc = new Doc()
  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: document,
    token: token(actor, 'user'),
    document: doc,
  })

  return {
    provider,
    doc,
    markdown: () => toMarkdown(readBlocks(doc)),
    close: () => {
      provider.destroy()
      doc.destroy()
    },
  }
}

export async function synced(one: Replica) {
  await waitFor('a synced replica', () => one.provider.synced)
}

export async function roomText(
  app: { url: string },
  document: string,
  actor: string,
): Promise<string> {
  const one = replica(app, document, actor)

  try {
    await synced(one)

    return one.markdown()
  } finally {
    one.close()
  }
}
