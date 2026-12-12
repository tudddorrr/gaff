import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { knownSource } from '../../connectors/sources.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { newId } from '../../db/ids.ts'
import { nextFree } from '../names.ts'
import { BAD_REQUEST, CREATED, Refusal, body, required } from '../reply.ts'
import { connectorView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/connectors', async (request, reply) => {
    const fields = body(request.body)
    // A new row lands unnamed, so its name box opens empty for the person to fill.
    const wanted = typeof fields.name === 'string' ? fields.name.trim() : ''
    const raw = required(fields.source, 'source')
    const source = knownSource(raw)

    if (source === null) {
      throw new Refusal(BAD_REQUEST, 'unknown_source', { source: raw })
    }

    const scoped = deps.em.fork()
    const held = await scoped.find(Connector, {}, { fields: ['name'] })
    const connector = scoped.create(Connector, {
      id: newId<'Connector'>(),
      ownerId: deps.owner,
      source,
      name: wanted === '' ? '' : nextFree(wanted, new Set(held.map((one) => one.name))),
      // The row lands empty, so its dialog can show every box before a person fills them.
      values: {},
      createdAt: new Date(),
    })

    scoped.persist(connector)
    await scoped.flush()

    return reply.code(CREATED).send({ connector: connectorView(connector) })
  })
}
