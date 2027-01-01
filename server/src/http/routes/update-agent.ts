import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { agentOf, updateAgent } from '../../agent/agents.ts'
import { agentSettings } from '../agent-form.ts'
import { NOT_FOUND, RefusalError, pathId } from '../reply.ts'
import { agentView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.patch<{ Params: { id: string } }>('/agents/:id', async (request) => {
    const id = pathId<'Agent'>(request.params.id, 'no_such_agent')
    const held = await agentOf(deps.em, deps.owner, id)

    if (held === null) {
      throw new RefusalError(NOT_FOUND, 'no_such_agent')
    }

    const agent = await updateAgent({
      em: deps.em,
      owner: deps.owner,
      id,
      settings: agentSettings(request.body, agentView(held)),
    })

    if (agent === null) {
      throw new RefusalError(NOT_FOUND, 'no_such_agent')
    }

    return { agent }
  })
}
