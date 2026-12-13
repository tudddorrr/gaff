import type { Connector } from '../db/entities/Connector.ts'
import type { Document } from '../db/entities/Document.ts'
import type { Folder } from '../db/entities/Folder.ts'
import type { ConnectorId, DocumentId, FolderId } from '../db/ids.ts'

export type FolderView = {
  id: FolderId
  parentId: FolderId | null
  name: string
  position: number
}

// A connector's fields reach the device's own page, and no other answer carries them.
export type ConnectorView = {
  id: ConnectorId
  source: string
  name: string
  values: Record<string, string>
}

export type DocumentView = {
  id: DocumentId
  title: string
  folderId: FolderId | null
  position: number
}

export function folderView(folder: Folder): FolderView {
  return {
    id: folder.id,
    parentId: folder.parent?.id ?? null,
    name: folder.name,
    position: Number(folder.position),
  }
}

export function connectorView(connector: Connector): ConnectorView {
  return {
    id: connector.id,
    source: connector.source,
    name: connector.name,
    values: connector.values,
  }
}

export function documentView(document: Document): DocumentView {
  return {
    id: document.id,
    title: document.title,
    folderId: document.folder?.id ?? null,
    position: Number(document.position),
  }
}
