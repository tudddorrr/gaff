import { defineEntity, p } from '@mikro-orm/sql'
import type { ActivityId, UserId, WorkspaceId } from '../ids.ts'

export const ActivitySchema = defineEntity({
  name: 'Activity',
  properties: {
    id: p.integer().primary(),
    scopeId: p.string(),
    actorId: p.string(),
    actorKind: p.string(),
    action: p.string(),
    targetType: p.string(),
    targetId: p.string(),
    at: p.datetime(),
    data: p.json().nullable(),
  },
  indexes: [{ properties: ['scopeId', 'at'] }],
})

export class Activity extends ActivitySchema.class {
  declare id: ActivityId
  declare scopeId: WorkspaceId
  declare actorId: UserId
}
ActivitySchema.setClass(Activity)
