import { MikroORM } from '@mikro-orm/sql'
import { ormConfig } from './config.ts'

export function createOrm(dbName?: string) {
  return MikroORM.init(ormConfig(dbName))
}
