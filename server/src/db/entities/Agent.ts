import { defineEntity, p } from '@mikro-orm/sql'
import type { ProviderId } from '../../agent/provider.ts'
import type { AgentId, UserId } from '../ids.ts'

export const AgentSchema = defineEntity({
  name: 'Agent',
  properties: {
    id: p.string().primary(),
    ownerId: p.string(),
    provider: p.string(),
    name: p.string(),
    instructions: p.text().nullable(),
    model: p.string(),
    // The level the model reasons at, out of the ones its catalog entry lists.
    effort: p.string().nullable(),
    keyEnc: p.text().nullable(),
    createdAt: p.datetime(),
    updatedAt: p.datetime().onUpdate(() => new Date()),
  },
})

export class Agent extends AgentSchema.class {
  declare id: AgentId
  declare ownerId: UserId
  declare provider: ProviderId
}

AgentSchema.setClass(Agent)
