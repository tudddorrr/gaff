import type { EntityManager } from '@mikro-orm/sql'
import type { DocumentId, UserId } from '../db/ids.ts'
import { AgentEditRef } from '../db/entities/AgentEditRef.ts'
import { AgentEditSource } from '../db/entities/AgentEditSource.ts'
import { Document } from '../db/entities/Document.ts'
import { newId } from '../db/ids.ts'

// A summary is a caption, not the block again.
const SUMMARY_CHARS = 200

export type Source = {
  summary: string | null
  refs: Array<{ source: string; externalId: string }>
}

// One row per block an agent writes, so a later ask can say what stood behind it.
export async function recordSource(
  em: EntityManager,
  edit: {
    document: DocumentId
    owner: UserId
    region: string
    body: string
    // The outside rows the block was written from, which a citation names.
    refs?: Array<{ source: string; externalId: string }>
  },
): Promise<void> {
  const scoped = em.fork()
  const line = edit.body.trim().split('\n')[0] ?? ''
  const source = scoped.create(AgentEditSource, {
    id: newId<'AgentEditSource'>(),
    document: scoped.getReference(Document, edit.document),
    ownerId: edit.owner,
    regionId: edit.region,
    // The region id names the edit, so the anchor stays empty until a relative position is stored.
    anchor: new Uint8Array(),
    summary: line.slice(0, SUMMARY_CHARS),
    createdAt: new Date(),
  })

  scoped.persist(source)

  for (const ref of edit.refs ?? []) {
    scoped.persist(
      scoped.create(AgentEditRef, {
        editSource: source,
        source: ref.source,
        externalId: ref.externalId,
      }),
    )
  }

  await scoped.flush()
}

export async function sourcesOf(
  em: EntityManager,
  document: DocumentId,
  region: string,
): Promise<Array<Source>> {
  const rows = await em
    .fork()
    .find(
      AgentEditSource,
      { document, regionId: region },
      { orderBy: { createdAt: 'desc' }, populate: ['refs'] },
    )

  return rows.map((row) => ({
    summary: row.summary ?? null,
    refs: row.refs.getItems().map((ref) => ({ source: ref.source, externalId: ref.externalId })),
  }))
}
