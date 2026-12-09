import type { EntityManager } from '@mikro-orm/sql'
import type { UserId } from '../db/ids.ts'
import type { Rooms } from '../sync/server.ts'

export type Deps = {
  em: EntityManager
  owner: UserId
  rooms: Rooms
}
