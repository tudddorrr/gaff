import { defineEntity, p } from '@mikro-orm/sql'
import type { ExternalResourceId, UserId } from '../ids.ts'

export const ExternalResourceSchema = defineEntity({
  name: 'ExternalResource',
  properties: {
    id: p.string().primary(),
    ownerId: p.string(),
    source: p.string(),
    externalId: p.string(),
    title: p.string(),
    body: p.text(),
    raw: p.json().nullable(),
    fetchedAt: p.datetime(),
  },
  uniques: [{ properties: ['ownerId', 'source', 'externalId'] }],
})

export class ExternalResource extends ExternalResourceSchema.class {
  declare id: ExternalResourceId
  declare ownerId: UserId
}
ExternalResourceSchema.setClass(ExternalResource)
