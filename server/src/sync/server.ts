import type { WebSocketLike } from '@hocuspocus/server'
import type { EntityManager } from '@mikro-orm/sql'
import type { IncomingMessage } from 'node:http'
import type { Duplex } from 'node:stream'
import { Hocuspocus } from '@hocuspocus/server'
import nodeAdapter from 'crossws/adapters/node'
import { Doc, applyUpdate } from 'yjs'
import type { AgentRunId, DocumentId, UserId } from '../db/ids.ts'
import type { StoredBlock } from './blocks.ts'
import type { ActorKind } from './token.ts'
import { Document } from '../db/entities/Document.ts'
import { asId } from '../db/ids.ts'
import { LEGACY_TEXT, migrate, parseMarkdown, readBlocks } from './blocks.ts'
import { UpdateLog } from './log.ts'
import { actorFrom } from './token.ts'

export type Context = {
  actorId: UserId
  actorKind: ActorKind
  runId: AgentRunId | null
}

// The blocks a document's pane holds, named the same in crates/gaff/src/sync.rs.
export { BLOCKS } from './blocks.ts'

// A room that a server-side writer holds open, so an agent writes into the same copy as every client.
export type Room = {
  read: <T>(view: (doc: Doc) => T) => Promise<T>
  transact: (write: (doc: Doc) => void) => Promise<void>
  // Where the run stands in the document and what it is doing, so every window draws it. Null clears it.
  aware: (
    state: {
      name: string
      line?: number | null
      progress?: string
      status?: string | null
      place?: { kind: string; text?: string } | null
    } | null,
  ) => Promise<void>
  close: () => Promise<void>
}

export type Rooms = {
  open: (document: DocumentId, context: Context) => Promise<Room>
  blocks: (document: DocumentId) => Promise<Array<StoredBlock>>
}

type Connection = ReturnType<Hocuspocus<Context>['handleConnection']>

const NORMAL_CLOSURE = 1000

function refuse(reason: string): never {
  throw Object.assign(new Error(reason), { reason })
}

function documentId(name: string): DocumentId {
  try {
    return asId<'Document'>(name)
  } catch {
    return refuse('unknown document')
  }
}

type SearchDoc = {
  doc: Doc
  blocks: Array<StoredBlock> | null
}

type PartialSocket = {
  send?: (data: string | ArrayBufferLike | Blob | ArrayBufferView) => void
  close?: (code?: number, reason?: string) => void
  readyState?: number
}

// hocuspocus needs a full socket, and crossws hands out a partial one that only carries these.
function socketOf(websocket: PartialSocket): WebSocketLike {
  return {
    send: (data) => {
      websocket.send?.(data)
    },
    close: (code, reason) => {
      websocket.close?.(code, reason)
    },
    readyState: websocket.readyState ?? 0,
  }
}

export function createSync(em: EntityManager) {
  const log = new UpdateLog(em)
  const connections = new Map<string, Connection>()
  const searched = new Map<DocumentId, SearchDoc>()
  const queued = new Map<DocumentId, Array<Uint8Array>>()
  const loading = new Map<DocumentId, Promise<SearchDoc>>()

  const remember = (document: DocumentId, update: Uint8Array) => {
    const held = searched.get(document)

    if (held !== undefined) {
      applyUpdate(held.doc, update)
      held.blocks = null

      return
    }

    queued.get(document)?.push(update)
  }

  const docFor = (document: DocumentId): Promise<SearchDoc> => {
    const held = searched.get(document)

    if (held !== undefined) {
      return Promise.resolve(held)
    }

    const waiting = loading.get(document)

    if (waiting !== undefined) {
      return waiting
    }

    const updates: Array<Uint8Array> = []

    queued.set(document, updates)

    const promise = (async () => {
      try {
        const merged = await log.peek(document)
        const doc = new Doc()

        if (merged !== null) {
          applyUpdate(doc, merged)
        }

        for (const update of updates) {
          applyUpdate(doc, update)
        }

        const next: SearchDoc = { doc, blocks: null }

        searched.set(document, next)

        return next
      } finally {
        queued.delete(document)
        loading.delete(document)
      }
    })()

    loading.set(document, promise)

    return promise
  }

  const blocksOf = (held: SearchDoc): Array<StoredBlock> => {
    if (held.blocks !== null) {
      return held.blocks
    }

    const stored = readBlocks(held.doc)

    if (stored.length > 0) {
      held.blocks = stored

      return stored
    }

    // A legacy document has no block ids until a room opens and migrates it.
    const legacy = held.doc.getText(LEGACY_TEXT).toJSON()
    const blocks =
      legacy.trim() === '' ? [] : parseMarkdown(legacy).map((block) => ({ ...block, id: '' }))

    held.blocks = blocks

    return blocks
  }

  const hocuspocus = new Hocuspocus<Context>({
    quiet: true,
    async onAuthenticate({ token, documentName }) {
      const actor = actorFrom(token)

      if (actor === null) {
        refuse('invalid token')
      }

      const document = documentId(documentName)
      const found = await em.fork().count(Document, { id: document })

      if (found === 0) {
        refuse('unknown document')
      }

      return actor
    },
    async onLoadDocument({ document, documentName }) {
      const update = await log.replay(documentId(documentName))

      if (update !== null) {
        applyUpdate(document, update)
      }
    },
    // Hocuspocus wires document.onUpdate after onLoadDocument resolves, so the migration's
    // transaction is written down only when it runs here, after the load hooks.
    async afterLoadDocument({ document, context }) {
      migrate(document, { source: 'local', context })
    },
    async onChange({ documentName, update, context }) {
      const document = documentId(documentName)

      log.buffer({
        document,
        update,
        actorId: context.actorId,
        actorKind: context.actorKind,
        runId: context.runId,
      })
      remember(document, update)
    },
    async beforeUnloadDocument({ documentName }) {
      const document = documentId(documentName)

      await log.flush(document)
      log.forget(document)
    },
  })

  const rooms: Rooms = {
    async blocks(document) {
      return blocksOf(await docFor(document))
    },
    async open(document, context) {
      const connection = await hocuspocus.openDirectConnection(document, context)

      return {
        read<T>(view: (doc: Doc) => T) {
          return new Promise<T>((resolve, reject) => {
            connection
              .transact((doc) => {
                resolve(view(doc))
              })
              .catch(reject)
          })
        },
        transact: (write) => connection.transact((doc) => write(doc)),
        async aware(state) {
          const awareness = connection.document?.awareness

          if (awareness === undefined) {
            return
          }

          if (state === null) {
            awareness.setLocalState(null)
          } else {
            // Each report replaces the whole gaff state, so a step that sends no line or place
            // clears the ones before it. The whole state is set because the document's awareness
            // starts null, and a field update on a null state is dropped.
            const local = awareness.getLocalState() ?? {}

            awareness.setLocalState({ ...local, gaff: { ...state, agent: true } })
          }
        },
        close: () => connection.disconnect(),
      }
    },
  }

  // hocuspocus's Server class opens its own port, so its core is mounted here.
  const adapter = nodeAdapter({
    hooks: {
      open(peer) {
        const connection = hocuspocus.handleConnection(socketOf(peer.websocket), peer.request)

        connections.set(peer.id, connection)
      },
      message(peer, message) {
        connections.get(peer.id)?.handleMessage(message.uint8Array())
      },
      close(peer, event) {
        connections
          .get(peer.id)
          ?.handleClose({ code: event.code ?? NORMAL_CLOSURE, reason: event.reason ?? '' })
        connections.delete(peer.id)
      },
      error(peer, error) {
        console.error(`gaff: websocket error on ${peer.id}`, error)
      },
    },
  })

  return {
    upgrade: (request: IncomingMessage, socket: Duplex, head: Buffer) => {
      void adapter.handleUpgrade(request, socket, head)
    },
    rooms,
    async close() {
      await log.flushAll()
      await adapter.close()
    },
  }
}
