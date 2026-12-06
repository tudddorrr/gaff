import { defineEntity, p } from '@mikro-orm/sql'
import type { DocumentId, UserId } from '../ids.ts'
import { Folder } from './Folder.ts'

export const DocumentSchema = defineEntity({
  name: 'Document',
  properties: {
    id: p.string().primary(),
    title: p.string(),
    position: p.double(),
    folder: () => p.manyToOne(Folder).nullable(),
    ownerId: p.string(),
    createdAt: p.datetime(),
    updatedAt: p.datetime().onUpdate(() => new Date()),
    sharedAt: p.datetime().nullable(),
    syncedAt: p.datetime().nullable(),
  },
  indexes: [{ properties: ['folder'] }, { properties: ['ownerId'] }],
})

export class Document extends DocumentSchema.class {
  declare id: DocumentId
  declare ownerId: UserId
}
DocumentSchema.setClass(Document)
