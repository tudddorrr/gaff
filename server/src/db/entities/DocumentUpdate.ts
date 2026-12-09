import { defineEntity, p } from '@mikro-orm/sql'
import type { AgentRunId, DocumentUpdateId, UserId } from '../ids.ts'
import { Document } from './Document.ts'

export const DocumentUpdateSchema = defineEntity({
  name: 'DocumentUpdate',
  properties: {
    id: p.integer().primary(),
    document: () => p.manyToOne(Document).deleteRule('cascade'),
    seq: p.integer(),
    payload: p.blob(),
    actorId: p.string(),
    actorKind: p.string(),
    runId: p.string().nullable(),
    createdAt: p.datetime(),
  },
  uniques: [{ properties: ['document', 'seq'] }],
})

export class DocumentUpdate extends DocumentUpdateSchema.class {
  declare id: DocumentUpdateId
  declare actorId: UserId
  declare runId: AgentRunId | null
}
DocumentUpdateSchema.setClass(DocumentUpdate)
