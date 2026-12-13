import { defineEntity, p } from '@mikro-orm/sql'
import type { Source } from '../../connectors/sources.ts'
import type { ConnectorId, UserId } from '../ids.ts'

export const ConnectorSchema = defineEntity({
  name: 'Connector',
  properties: {
    id: p.string().primary(),
    ownerId: p.string(),
    source: p.string(),
    name: p.string(),
    // The service's fields, keyed by their name. Trello holds a key and a token.
    values: p.json(),
    createdAt: p.datetime(),
  },
})

export class Connector extends ConnectorSchema.class {
  declare id: ConnectorId
  declare ownerId: UserId
  declare source: Source
  declare values: Record<string, string>
}

ConnectorSchema.setClass(Connector)
