import { defineEntity, p } from '@mikro-orm/sql'
import type { AgentEditSourceId, UserId } from '../ids.ts'
import { AgentEditRef } from './AgentEditRef.ts'
import { Document } from './Document.ts'

export const AgentEditSourceSchema = defineEntity({
  name: 'AgentEditSource',
  properties: {
    id: p.string().primary(),
    document: () => p.manyToOne(Document).deleteRule('cascade'),
    ownerId: p.string(),
    regionId: p.string(),
    anchor: p.blob(),
    summary: p.text().nullable(),
    createdAt: p.datetime(),
    refs: () => p.oneToMany(AgentEditRef).mappedBy('editSource'),
  },
  indexes: [{ properties: ['document', 'regionId'] }],
})

export class AgentEditSource extends AgentEditSourceSchema.class {
  declare id: AgentEditSourceId
  declare ownerId: UserId
  declare regionId: string
}
AgentEditSourceSchema.setClass(AgentEditSource)
