import type { EntityManager } from '@mikro-orm/sql'
import type { ConnectorId } from '../db/ids.ts'
import type { Checked } from './mcp/check.ts'
import type { Source } from './sources.ts'
import { checkMcp } from './mcp/check.ts'

// One probe that says whether the values answer, and what the server needs when they do not.
export async function check({
  em,
  id,
  source,
  values,
}: {
  em: EntityManager
  id: ConnectorId
  source: Source
  values: Record<string, string>
}): Promise<Checked> {
  switch (source) {
    case 'trello':
    case 'mcp':
      return checkMcp(em, id, values)
  }
}

export type { Checked }
