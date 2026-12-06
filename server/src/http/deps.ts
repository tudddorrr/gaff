import type { EntityManager } from '@mikro-orm/sql'
import type { UserId } from '../db/ids.ts'

export type Deps = {
  em: EntityManager
  owner: UserId
}
