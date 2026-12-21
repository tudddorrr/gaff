import type { EntityManager } from '@mikro-orm/sql'
import { Document } from '../db/entities/Document.ts'
import { Folder } from '../db/entities/Folder.ts'

// A new row takes the next number past the highest one either kind holds at its level.
export async function nextPosition(em: EntityManager, parent: Folder | null): Promise<number> {
  const folders = await em.find(Folder, { parent }, { fields: ['position'] })
  const documents = await em.find(Document, { folder: parent }, { fields: ['position'] })
  const last = Math.max(
    0,
    ...folders.map((folder) => Number(folder.position)),
    ...documents.map((document) => Number(document.position)),
  )

  return last + 1
}
