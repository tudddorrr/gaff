import type { Document } from '../db/entities/Document.ts'
import type { Folder } from '../db/entities/Folder.ts'
import type { DocumentId, FolderId } from '../db/ids.ts'

export type FolderView = {
  id: FolderId
  parentId: FolderId | null
  name: string
  position: number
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

export function documentView(document: Document): DocumentView {
  return {
    id: document.id,
    title: document.title,
    folderId: document.folder?.id ?? null,
    position: Number(document.position),
  }
}
