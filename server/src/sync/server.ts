import type { WebSocketLike } from '@hocuspocus/server'
import type { EntityManager } from '@mikro-orm/sql'
import type { IncomingMessage } from 'node:http'
import type { Duplex } from 'node:stream'
import type * as Y from 'yjs'
import { Hocuspocus } from '@hocuspocus/server'
import nodeAdapter from 'crossws/adapters/node'
import { applyUpdate } from 'yjs'
import type { AgentRunId, DocumentId, UserId } from '../db/ids.ts'
import type { ActorKind } from './token.ts'
import { Document } from '../db/entities/Document.ts'
import { asId } from '../db/ids.ts'
import { UpdateLog } from './log.ts'
import { actorFrom } from './token.ts'

export type Context = {
  actorId: UserId
  actorKind: ActorKind
  runId: AgentRunId | null
}

// The Y.Text a document's pane holds, named the same in crates/gaff/src/sync.rs.
export const TEXT = 'content'

// A room that a server-side writer holds open, so an agent writes into the same copy as every client.
export type Room = {
  read: <T>(view: (doc: Y.Doc) => T) => Promise<T>
  transact: (write: (doc: Y.Doc) => void) => Promise<void>
  close: () => Promise<void>
}

export type Rooms = {
  open: (document: DocumentId, context: Context) => Promise<Room>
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

export function createSync(em: EntityManager) {
  const log = new UpdateLog(em)
  const connections = new Map<string, Connection>()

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
      const updates = await log.replay(documentId(documentName))

      for (const update of updates) {
        applyUpdate(document, update)
      }
    },
    async onChange({ documentName, update, context }) {
      log.buffer(
        documentId(documentName),
        update,
        context.actorId,
        context.actorKind,
        context.runId,
      )
    },
    async beforeUnloadDocument({ documentName }) {
      const document = documentId(documentName)

      await log.flush(document)
      log.forget(document)
    },
  })

  const rooms: Rooms = {
    async open(document, context) {
      const connection = await hocuspocus.openDirectConnection(document, context)

      return {
        async read<T>(view: (doc: Y.Doc) => T) {
          let seen: T

          await connection.transact((doc) => {
            seen = view(doc)
          })

          return seen!
        },
        transact: (write) => connection.transact((doc) => write(doc)),
        close: () => connection.disconnect(),
      }
    },
  }

  // hocuspocus's Server class opens its own port, so its core is mounted here.
  const adapter = nodeAdapter({
    hooks: {
      open(peer) {
        const connection = hocuspocus.handleConnection(
          peer.websocket as unknown as WebSocketLike,
          peer.request,
        )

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
