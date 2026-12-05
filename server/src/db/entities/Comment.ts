import { defineEntity, p } from '@mikro-orm/sql'
import type { CommentId, UserId } from '../ids.ts'
import { Document } from './Document.ts'

export const CommentSchema = defineEntity({
  name: 'Comment',
  properties: {
    id: p.string().primary(),
    document: () => p.manyToOne(Document).deleteRule('cascade'),
    authorId: p.string(),
    anchor: p.blob(),
    body: p.text(),
    resolvedAt: p.datetime().nullable(),
    createdAt: p.datetime(),
  },
  indexes: [{ properties: ['document'] }],
})

export class Comment extends CommentSchema.class {
  declare id: CommentId
  declare authorId: UserId
}
CommentSchema.setClass(Comment)
