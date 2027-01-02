import type { EntityManager } from '@mikro-orm/sql'
import type { ConnectorId, FolderId } from '../db/ids.ts'
import { Connector } from '../db/entities/Connector.ts'
import { Folder } from '../db/entities/Folder.ts'
import { NOT_FOUND, RefusalError } from './reply.ts'

// A folder named in a body has to exist before a request can land.
export async function folderOf(scoped: EntityManager, id: FolderId): Promise<Folder> {
  const folder = await scoped.findOne(Folder, { id })

  if (folder === null) {
    throw new RefusalError(NOT_FOUND, 'no_such_folder')
  }

  return folder
}

// A body that says `null` names the root, which is no folder at all.
export async function maybeFolder(
  scoped: EntityManager,
  id: FolderId | null | undefined,
): Promise<Folder | null> {
  if (id === null || id === undefined) {
    return null
  }

  return folderOf(scoped, id)
}

export async function movedFolder({
  scoped,
  value,
  current,
}: {
  scoped: EntityManager
  value: FolderId | null | undefined
  current: Folder | null
}): Promise<Folder | null> {
  if (value === undefined) {
    return current
  }

  return value === null ? null : folderOf(scoped, value)
}

export async function connectorOf(scoped: EntityManager, id: ConnectorId): Promise<Connector> {
  const connector = await scoped.findOne(Connector, { id })

  if (connector === null) {
    throw new RefusalError(NOT_FOUND, 'no_such_connector')
  }

  return connector
}
