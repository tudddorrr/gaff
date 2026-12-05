import { defineEntity, p } from '@mikro-orm/sql'
import type { AgentEditRefId } from '../ids.ts'
import { AgentEditSource } from './AgentEditSource.ts'

export const AgentEditRefSchema = defineEntity({
  name: 'AgentEditRef',
  properties: {
    id: p.integer().primary(),
    editSource: () => p.manyToOne(AgentEditSource).deleteRule('cascade'),
    source: p.string(),
    externalId: p.string(),
  },
  uniques: [{ properties: ['editSource', 'source', 'externalId'] }],
  indexes: [{ properties: ['source', 'externalId'] }],
})

export class AgentEditRef extends AgentEditRefSchema.class {
  declare id: AgentEditRefId
}
AgentEditRefSchema.setClass(AgentEditRef)
