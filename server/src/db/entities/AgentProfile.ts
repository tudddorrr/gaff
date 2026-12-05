import { defineEntity, p } from '@mikro-orm/sql'
import type { UserId } from '../ids.ts'

export const AgentProfileSchema = defineEntity({
  name: 'AgentProfile',
  properties: {
    userId: p.string().primary(),
    displayName: p.string(),
    instructions: p.text().nullable(),
    model: p.string(),
    baseUrl: p.string().nullable(),
    keyEnc: p.text().nullable(),
    createdAt: p.datetime(),
    updatedAt: p.datetime().onUpdate(() => new Date()),
  },
})

export class AgentProfile extends AgentProfileSchema.class {
  declare userId: UserId
}
AgentProfileSchema.setClass(AgentProfile)
