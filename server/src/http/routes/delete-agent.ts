import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { removeAgent } from '../../agent/agents.ts'
import { NOT_FOUND, NO_CONTENT, RefusalError, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete<{ Params: { id: string } }>('/agents/:id', async (request, reply) => {
    const id = pathId<'Agent'>(request.params.id, 'no_such_agent')

    if (!(await removeAgent(deps.em, deps.owner, id))) {
      throw new RefusalError(NOT_FOUND, 'no_such_agent')
    }

    return reply.code(NO_CONTENT).send()
  })
}
