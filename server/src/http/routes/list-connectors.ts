import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { SERVICES } from '../../connectors/sources.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { connectorView } from '../views.ts'

// Reads connector secrets back in clear text, for the device's own page. The remote role holds
// no connector keys, so it never registers this route.
export function register(app: FastifyInstance, deps: Deps) {
  app.get('/connectors', async () => {
    const connectors = await deps.em.fork().find(Connector, {}, { orderBy: { createdAt: 'asc' } })

    // The services go with the rows, so the page keeps no list of its own.
    return { connectors: connectors.map(connectorView), services: Object.values(SERVICES) }
  })
}
