import type { EntityManager } from '@mikro-orm/sql'
import { HocuspocusProvider } from '@hocuspocus/provider'
import * as Y from 'yjs'
import type { DocumentId, UserId } from '../src/db/ids.ts'
import { Document } from '../src/db/entities/Document.ts'
import { newId } from '../src/db/ids.ts'
import { readBlocks, toMarkdown } from '../src/sync/blocks.ts'
import { token } from '../src/sync/token.ts'

export const WAIT_MS = 10000
export const PATIENCE_MS = 20

export const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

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

export type Answer = { status: number; body: Record<string, unknown> }

export function client(app: { url: string }) {
  return async function call(method: string, path: string, payload?: unknown): Promise<Answer> {
    const response = await fetch(`${app.url}${path}`, {
      method,
      headers: payload === undefined ? {} : { 'content-type': 'application/json' },
      body: payload === undefined ? undefined : JSON.stringify(payload),
    })
    const text = await response.text()

    return {
      status: response.status,
      body: text === '' ? {} : (JSON.parse(text) as Record<string, unknown>),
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
  doc: Y.Doc
  markdown: () => string
  close: () => void
}

export function replica(app: { url: string }, document: DocumentId, actor: string): Replica {
  const doc = new Y.Doc()
  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: document,
    token: token(actor as UserId, 'user'),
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
  document: DocumentId,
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
