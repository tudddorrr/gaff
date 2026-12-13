import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { createAgent } from '../../agent/agents.ts'
import { agentSettings } from '../agent-form.ts'
import { CREATED } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/agents', async (request, reply) => {
    const agent = await createAgent(deps.em, deps.owner, agentSettings(request.body, null))

    return reply.code(CREATED).send({ agent })
  })
}
