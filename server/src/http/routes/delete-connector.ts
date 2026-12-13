import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { NOT_FOUND, NO_CONTENT, Refusal, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete('/connectors/:id', async (request, reply) => {
    const id = pathId<'Connector'>((request.params as { id: string }).id, 'no_such_connector')
    const scoped = deps.em.fork()
    const connector = await scoped.findOne(Connector, { id })

    if (connector === null) {
      throw new Refusal(NOT_FOUND, 'no_such_connector')
    }

    // The cards this connector read stay in external_resource, which nothing removes today.
    scoped.remove(connector)
    await scoped.flush()

    return reply.code(NO_CONTENT).send()
  })
}
