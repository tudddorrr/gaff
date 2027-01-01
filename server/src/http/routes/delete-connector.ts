import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { connectorOf } from '../find.ts'
import { NO_CONTENT, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete<{ Params: { id: string } }>('/connectors/:id', async (request, reply) => {
    const id = pathId<'Connector'>(request.params.id, 'no_such_connector')
    const scoped = deps.em.fork()
    const connector = await connectorOf(scoped, id)

    scoped.remove(connector)
    await scoped.flush()

    return reply.code(NO_CONTENT).send()
  })
}
