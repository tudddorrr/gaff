import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { listAgents } from '../../agent/agents.ts'
import { PROVIDERS } from '../../agent/provider.ts'
import { providerView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.get('/agents', async () => ({
    agents: await listAgents(deps.em, deps.owner),
    // The subscriptions go with the rows, so the page keeps no list of its own.
    providers: PROVIDERS.map(providerView),
  }))
}
