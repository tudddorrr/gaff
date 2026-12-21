import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { SERVICES, knownSource } from '../../connectors/sources.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { connectorOf } from '../find.ts'
import { nextFree } from '../names.ts'
import { BAD_REQUEST, Refusal, body, pathId, required } from '../reply.ts'
import { connectorView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.patch('/connectors/:id', async (request) => {
    const id = pathId<'Connector'>((request.params as { id: string }).id, 'no_such_connector')
    const scoped = deps.em.fork()
    const connector = await connectorOf(scoped, id)
    const source = knownSource(connector.source)

    if (source === null) {
      throw new Refusal(BAD_REQUEST, 'unknown_source', { source: connector.source })
    }

    const fields = body(request.body)

    if ('name' in fields) {
      const held = await scoped.find(Connector, { id: { $ne: id } }, { fields: ['name'] })

      connector.name = nextFree(required(fields.name, 'name'), new Set(held.map((one) => one.name)))
    }

    // A box a service does not ask for is dropped, so a row never holds a field no dialog shows.
    if (typeof fields.values === 'object' && fields.values !== null) {
      const asked = SERVICES[source].fields.map((field) => field.name)
      const given = fields.values as Record<string, unknown>
      const values: Record<string, string> = {}

      for (const name of asked) {
        const value = given[name]

        values[name] = typeof value === 'string' ? value.trim() : (connector.values[name] ?? '')
      }

      connector.values = values
    }

    await scoped.flush()

    return { connector: connectorView(connector) }
  })
}
