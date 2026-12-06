import type { EntityManager } from '@mikro-orm/sql'
import { Folder } from '../db/entities/Folder.ts'
import { NOT_FOUND, Refusal, bodyId } from './reply.ts'

// A folder named in a body has to exist before a request can land.
export async function folderOf(
  scoped: EntityManager,
  value: unknown,
  field: string,
): Promise<Folder> {
  const folder = await scoped.findOne(Folder, { id: bodyId<'Folder'>(value, field) })

  if (folder === null) {
    throw new Refusal(NOT_FOUND, 'no_such_folder')
  }

  return folder
}

// A body that says `null` names the root, which is no folder at all.
export async function maybeFolder(
  scoped: EntityManager,
  value: unknown,
  field: string,
): Promise<Folder | null> {
  if (value === null || value === undefined) {
    return null
  }

  return folderOf(scoped, value, field)
}
