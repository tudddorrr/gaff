import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { agentOf, updateAgent } from '../../agent/agents.ts'
import { agentSettings } from '../agent-form.ts'
import { NOT_FOUND, Refusal, pathId } from '../reply.ts'
import { agentView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.patch('/agents/:id', async (request) => {
    const id = pathId<'Agent'>((request.params as { id: string }).id, 'no_such_agent')
    const held = await agentOf(deps.em, deps.owner, id)

    if (held === null) {
      throw new Refusal(NOT_FOUND, 'no_such_agent')
    }

    const agent = await updateAgent(
      deps.em,
      deps.owner,
      id,
      agentSettings(request.body, agentView(held)),
    )

    if (agent === null) {
      throw new Refusal(NOT_FOUND, 'no_such_agent')
    }

    return { agent }
  })
}
