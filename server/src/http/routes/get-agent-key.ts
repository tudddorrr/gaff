import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { agentKey } from '../../agent/agents.ts'
import { NOT_FOUND, Refusal, pathId } from '../reply.ts'

// Reads one agent's key back in clear text, for the device's own page. The remote role holds no
// model keys, so it never registers this route.
export function register(app: FastifyInstance, deps: Deps) {
  app.get('/agents/:id/key', async (request) => {
    const id = pathId<'Agent'>((request.params as { id: string }).id, 'no_such_agent')
    const key = await agentKey(deps.em, deps.owner, id)

    if (key === null) {
      throw new Refusal(NOT_FOUND, 'no_such_agent')
    }

    return { key }
  })
}
