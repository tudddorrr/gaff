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
import { migrate } from './blocks.ts'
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
  read: <T>(view: (doc: Y.Doc) => T) => Promise<T>
  transact: (write: (doc: Y.Doc) => void) => Promise<void>
  // Where the run stands in the document and what it is doing, so every window draws it. Null clears it.
  aware: (
    state: {
      name: string
      line?: number | null
      progress?: string
      place?: { kind: string; text?: string } | null
    } | null,
  ) => Promise<void>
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
    // Hocuspocus wires document.onUpdate after onLoadDocument resolves, so the migration's
    // transaction is written down only when it runs here, after the load hooks.
    async afterLoadDocument({ document, context }) {
      migrate(document, { source: 'local', context })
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
        async aware(state) {
          const awareness = connection.document?.awareness

          if (awareness === undefined) return

          if (state === null) {
            awareness.setLocalState(null)
          } else {
            // A progress-only update keeps the line the last write reported, and a write-only
            // update keeps the step the run last reported. The whole state is set because the
            // document's awareness starts null, and a field update on a null state is dropped.
            const local = awareness.getLocalState() ?? {}
            const held = local.gaff as Record<string, unknown> | undefined

            awareness.setLocalState({ ...local, gaff: { ...held, ...state, agent: true } })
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
