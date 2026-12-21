import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { connectorOf } from '../find.ts'
import { NO_CONTENT, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete('/connectors/:id', async (request, reply) => {
    const id = pathId<'Connector'>((request.params as { id: string }).id, 'no_such_connector')
    const scoped = deps.em.fork()
    const connector = await connectorOf(scoped, id)

    // The cards this connector read stay in external_resource, which nothing removes today.
    scoped.remove(connector)
    await scoped.flush()

    return reply.code(NO_CONTENT).send()
  })
}
