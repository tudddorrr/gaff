import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { removeAgent } from '../../agent/agents.ts'
import { NOT_FOUND, NO_CONTENT, Refusal, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete('/agents/:id', async (request, reply) => {
    const id = pathId<'Agent'>((request.params as { id: string }).id, 'no_such_agent')

    if (!(await removeAgent(deps.em, deps.owner, id))) {
      throw new Refusal(NOT_FOUND, 'no_such_agent')
    }

    return reply.code(NO_CONTENT).send()
  })
}
