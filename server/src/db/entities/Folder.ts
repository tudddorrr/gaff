import { defineEntity, p } from '@mikro-orm/sql'
import type { FolderId, UserId } from '../ids.ts'

export const FolderSchema = defineEntity({
  name: 'Folder',
  properties: {
    id: p.string().primary(),
    parent: () => p.manyToOne(Folder).nullable(),
    name: p.string(),
    position: p.integer(),
    ownerId: p.string(),
    createdAt: p.datetime(),
  },
})

export class Folder extends FolderSchema.class {
  declare id: FolderId
  declare ownerId: UserId
}
FolderSchema.setClass(Folder)
