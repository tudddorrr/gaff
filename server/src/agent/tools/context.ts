import type { EntityManager } from '@mikro-orm/sql'
import { jsonSchema } from 'ai'
import type { Ref } from '../../connectors/mcp/tools.ts'
import type { AgentRunId, DocumentId, UserId } from '../../db/ids.ts'
import type { Room } from '../../sync/server.ts'

export const NOTHING = jsonSchema<Record<string, never>>({
  type: 'object',
  properties: {},
  additionalProperties: false,
})

// Where a step lands in the document, by the words already standing there or about to stand
// there. The client words it, and a step that changes nothing carries none.
export type Place = { kind: 'heading' | 'block' | 'end'; text?: string }

// Where one run writes, and who it writes as.
export type RunContext = {
  room: Room
  em: EntityManager
  document: DocumentId
  owner: UserId
  runId: AgentRunId
  // The agent's name, so the room can say who is writing.
  name: string
  // The region this run wrote last, so an ask for sources names one block.
  last: string | null
  // The sources the connector tools read since the last write, which the next blocks came from.
  refs: Array<Ref>
  // Reports the step the run is on, and where it lands when it changes the document. The line
  // is the block index the write starts at, and None on a step that changes no block.
  progress: (step: string, place?: Place, line?: number) => Promise<void>
  // Reports the short line the agent wrote for the person watching, in place of the step name.
  status: (text: string) => Promise<void>
}
