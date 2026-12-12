import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { check } from '../../connectors/check.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { CONFLICT, Refusal, body, pathId } from '../reply.ts'

// A check runs before a row is saved, so the boxes it holds are the ones it sends, not the stored
// ones. It answers 200 or a refusal the dialog words.
export function register(app: FastifyInstance, deps: Deps) {
  app.post('/connectors/:id/check', async (request) => {
    const id = pathId<'Connector'>((request.params as { id: string }).id, 'no_such_connector')
    const connector = await deps.em.fork().findOne(Connector, { id })

    if (connector === null) {
      throw new Refusal(404, 'no_such_connector')
    }

    const fields = body(request.body)
    const sent = typeof fields.values === 'object' && fields.values !== null ? fields.values : {}
    const answer = await check(connector.source, {
      ...connector.values,
      ...(sent as Record<string, string>),
    })

    if (answer.status !== 200) {
      throw new Refusal(CONFLICT, 'connector_refused', {
        status: String(answer.status),
        field: answer.field ?? '',
      })
    }

    return { ok: true }
  })
}
