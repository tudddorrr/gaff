import { NodeSqliteDialect, SqliteDriver } from '@mikro-orm/sql'
import { mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { DATA_DIR } from '../env.ts'
import { Activity } from './entities/Activity.ts'
import { AgentEditRef } from './entities/AgentEditRef.ts'
import { AgentEditSource } from './entities/AgentEditSource.ts'
import { AgentProfile } from './entities/AgentProfile.ts'
import { Comment } from './entities/Comment.ts'
import { Connector } from './entities/Connector.ts'
import { Document } from './entities/Document.ts'
import { DocumentUpdate } from './entities/DocumentUpdate.ts'
import { ExternalResource } from './entities/ExternalResource.ts'
import { Folder } from './entities/Folder.ts'
import { User } from './entities/User.ts'
import { NamingStrategy, migrationName } from './naming.ts'

const ENTITIES = [
  AgentEditRef,
  AgentEditSource,
  AgentProfile,
  Activity,
  Comment,
  Connector,
  ExternalResource,
  DocumentUpdate,
  Document,
  Folder,
  User,
]

export function ormConfig(dbName: string = join(DATA_DIR, 'app.db')) {
  mkdirSync(dirname(dbName), { recursive: true })

  return {
    driver: SqliteDriver,
    dbName,
    driverOptions: new NodeSqliteDialect(dbName),
    namingStrategy: NamingStrategy,
    entities: ENTITIES,
    migrations: {
      path: join(import.meta.dirname, '../../migrations'),
      pathTs: join(import.meta.dirname, '../../migrations'),
      fileName: migrationName,
      silent: true,
    },
  }
}
