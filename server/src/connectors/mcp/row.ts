import type { EntityManager } from '@mikro-orm/sql'
import type { ConnectorId } from '../../db/ids.ts'
import { Connector } from '../../db/entities/Connector.ts'

export type Values = Record<string, string>

// A row, or the shape a check holds when its boxes were never saved.
export type Row = { id: ConnectorId; values: Values }

// Writes only the keys named, onto the row's stored values, so a token write never carries unsaved
// dialog boxes onto the row with it.
export async function writeKeys(em: EntityManager, id: ConnectorId, keys: Values): Promise<void> {
  const scoped = em.fork()
  const row = await scoped.findOne(Connector, { id })

  if (row === null) {
    return
  }

  row.values = { ...row.values, ...keys }

  await scoped.flush()
}
