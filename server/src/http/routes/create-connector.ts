import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { knownSource, presetUrl } from '../../connectors/sources.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { newId } from '../../db/ids.ts'
import { parse, text } from '../fields.ts'
import { nextFree } from '../names.ts'
import { BAD_REQUEST, CREATED, RefusalError } from '../reply.ts'
import { connectorView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/connectors', async (request, reply) => {
    const fields = parse(
      request.body,
      z.object({ name: z.string().catch('').optional(), source: text }),
    )
    // A new row lands unnamed, so its name box opens empty for the person to fill.
    const wanted = (fields.name ?? '').trim()
    const raw = fields.source
    const source = knownSource(raw)

    if (source === null) {
      throw new RefusalError(BAD_REQUEST, 'unknown_source', { source: raw })
    }

    const scoped = deps.em.fork()
    const held = await scoped.find(Connector, {}, { fields: ['name'] })
    const connector = scoped.create(Connector, {
      id: newId<'Connector'>(),
      ownerId: deps.owner,
      source,
      name: wanted === '' ? '' : nextFree(wanted, new Set(held.map((one) => one.name))),
      // A preset service starts on its own address, and a custom one opens on an empty box.
      values: presetUrl(source) === '' ? {} : { url: presetUrl(source) },
      createdAt: new Date(),
    })

    scoped.persist(connector)
    await scoped.flush()

    return reply.code(CREATED).send({ connector: connectorView(connector) })
  })
}
