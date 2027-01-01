import type { EntityManager } from '@mikro-orm/sql'
import { mergeUpdates } from 'yjs'
import type { AgentRunId, DocumentId, UserId } from '../db/ids.ts'
import type { ActorKind } from './token.ts'
import { Document } from '../db/entities/Document.ts'
import { DocumentUpdate } from '../db/entities/DocumentUpdate.ts'

export const FLUSH_MS = 1000
// A delete can land inside the flush window, and the room then has nowhere to write.
const GONE_DOCUMENT = /FOREIGN KEY constraint failed/

type Buffered = {
  updates: Array<Uint8Array>
  actorId: UserId
  actorKind: ActorKind
  runId: AgentRunId | null
  timer?: ReturnType<typeof setTimeout>
}

export class UpdateLog {
  private readonly em: EntityManager
  private readonly buffered = new Map<DocumentId, Buffered>()
  private readonly chains = new Map<DocumentId, Promise<unknown>>()
  private readonly nextSeq = new Map<DocumentId, number>()

  constructor(em: EntityManager) {
    this.em = em
  }

  private async stored(document: DocumentId) {
    const em = this.em.fork()
    const rows = await em.find(
      DocumentUpdate,
      { document },
      { orderBy: { seq: 'asc' }, fields: ['seq', 'payload'] },
    )

    return { rows, updates: rows.map((row) => new Uint8Array(row.payload)) }
  }

  async replay(document: DocumentId): Promise<Uint8Array | null> {
    const { rows, updates } = await this.stored(document)

    this.nextSeq.set(document, (rows.at(-1)?.seq ?? 0) + 1)

    return updates.length === 0 ? null : mergeUpdates(updates)
  }

  async peek(document: DocumentId): Promise<Uint8Array | null> {
    const { updates } = await this.stored(document)
    const buffered = this.buffered.get(document)?.updates ?? []
    const parts = [...updates, ...buffered]

    return parts.length === 0 ? null : mergeUpdates(parts)
  }

  // One row per second per room.
  buffer({
    document,
    update,
    actorId,
    actorKind,
    runId,
  }: {
    document: DocumentId
    update: Uint8Array
    actorId: UserId
    actorKind: ActorKind
    runId: AgentRunId | null
  }): void {
    const entry = this.buffered.get(document)

    if (entry === undefined) {
      this.buffered.set(document, { updates: [update], actorId, actorKind, runId })
      this.schedule(document)
      return
    }

    // The row names the actor of its first update in the window.
    if (entry.updates.length === 0) {
      entry.actorId = actorId
      entry.actorKind = actorKind
      entry.runId = runId
    }

    entry.updates.push(update)
    this.schedule(document)
  }

  private schedule(document: DocumentId): void {
    const entry = this.buffered.get(document)

    if (entry === undefined || entry.timer !== undefined) {
      return
    }

    entry.timer = setTimeout(() => this.fire(document), FLUSH_MS)
  }

  async flush(document: DocumentId): Promise<void> {
    const entry = this.buffered.get(document)

    if (entry === undefined) {
      return
    }

    if (entry.timer !== undefined) {
      clearTimeout(entry.timer)
      entry.timer = undefined
    }

    const updates = entry.updates.splice(0)

    if (updates.length === 0) {
      return
    }

    const { actorId, actorKind, runId } = entry

    try {
      await this.serial(document, () =>
        this.append({
          document,
          payload: mergeUpdates(updates),
          actorId,
          actorKind,
          runId,
        }),
      )
    } catch (error) {
      entry.updates.unshift(...updates)

      if (error instanceof Error && GONE_DOCUMENT.test(error.message)) {
        this.forget(document)

        return
      }

      throw error
    }
  }

  forget(document: DocumentId): void {
    this.buffered.delete(document)
    this.chains.delete(document)
    this.nextSeq.delete(document)
  }

  async flushAll(): Promise<void> {
    const documents = [...this.buffered.keys()]

    await Promise.all(
      documents.map(async (document) => {
        try {
          await this.flush(document)
        } catch (error) {
          console.error(`gaff: could not store updates for ${document}`, error)
        }
      }),
    )
  }

  private fire(document: DocumentId): void {
    const entry = this.buffered.get(document)

    if (entry === undefined) {
      return
    }

    entry.timer = undefined

    this.flush(document).catch((error: unknown) => {
      console.error(`gaff: could not store updates for ${document}`, error)

      if (entry.timer === undefined) {
        entry.timer = setTimeout(() => this.fire(document), FLUSH_MS)
      }
    })
  }

  // Serialises seq assignment per document, so two flushes cannot pick the same number.
  private serial<T>(document: DocumentId, task: () => Promise<T>): Promise<T> {
    const previous = this.chains.get(document) ?? Promise.resolve()
    const next = previous.then(task, task)

    this.chains.set(document, next)

    return next
  }

  private async append({
    document,
    payload,
    actorId,
    actorKind,
    runId,
  }: {
    document: DocumentId
    payload: Uint8Array
    actorId: UserId
    actorKind: ActorKind
    runId: AgentRunId | null
  }): Promise<void> {
    const em = this.em.fork()
    const seq = this.nextSeq.get(document) ?? 1

    this.nextSeq.set(document, seq + 1)

    em.persist(
      em.create(DocumentUpdate, {
        document: em.getReference(Document, document),
        seq,
        payload,
        actorId,
        actorKind,
        runId,
        createdAt: new Date(),
      }),
    )

    await em.flush()
  }
}
