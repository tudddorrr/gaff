import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { SERVICES, presetUrl } from '../../connectors/sources.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { parse, text, valueFields } from '../fields.ts'
import { connectorOf } from '../find.ts'
import { nextFree } from '../names.ts'
import { pathId } from '../reply.ts'
import { connectorView } from '../views.ts'

// What the old server gave a row, which a new address clears.
const FROM_SERVER = [
  'auth',
  'header',
  'scheme',
  'token',
  'access_token',
  'refresh_token',
  'expires_at',
  'client_id',
  'token_endpoint',
  'resource',
  'scope',
  'tools',
  'server',
  'reconnect',
]

export function register(app: FastifyInstance, deps: Deps) {
  app.patch<{ Params: { id: string } }>('/connectors/:id', async (request) => {
    const id = pathId<'Connector'>(request.params.id, 'no_such_connector')
    const scoped = deps.em.fork()
    const connector = await connectorOf(scoped, id)
    const fields = parse(request.body, z.object({ name: text.optional(), values: valueFields }))

    if (fields.name !== undefined) {
      const held = await scoped.find(Connector, { id: { $ne: id } }, { fields: ['name'] })

      connector.name = nextFree(fields.name, new Set(held.map((one) => one.name)))
    }

    if (fields.values !== undefined) {
      const asked = SERVICES[connector.source].fields.map((field) => field.name)
      const given = fields.values
      // The keys the server owns stay as they stand, so a save never drops a sign-in.
      const next: Record<string, string> = { ...connector.values }

      for (const name of asked) {
        const value = given[name]

        next[name] = typeof value === 'string' ? value.trim() : (connector.values[name] ?? '')
      }

      // A token box stands only when the server asked for one, so it saves what it holds.
      if (typeof given.token === 'string') {
        next.token = given.token.trim()
      }

      // A preset service keeps its own address.
      if (presetUrl(connector.source) !== '') {
        next.url = presetUrl(connector.source)
      }

      // A new address is a different server, so what the old one gave no longer holds.
      if ((next.url ?? '') !== (connector.values.url ?? '')) {
        for (const name of FROM_SERVER) {
          delete next[name]
        }
      }

      connector.values = next
    }

    await scoped.flush()

    return { connector: connectorView(connector) }
  })
}
