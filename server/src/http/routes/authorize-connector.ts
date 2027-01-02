import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { authorize } from '../../connectors/mcp/sign-in.ts'
import { strings } from '../../json.ts'
import { parse, valueFields } from '../fields.ts'
import { connectorOf } from '../find.ts'
import { CONFLICT, RefusalError, pathId } from '../reply.ts'

// Starts a sign-in for a row, with the boxes its dialog holds, so the url the browser goes to can
// carry an address the person typed but never saved.
export function register(app: FastifyInstance, deps: Deps) {
  app.post<{ Params: { id: string } }>('/connectors/:id/authorize', async (request) => {
    const id = pathId<'Connector'>(request.params.id, 'no_such_connector')
    const connector = await connectorOf(deps.em.fork(), id)
    const fields = parse(request.body, z.object({ values: valueFields }))
    // The address the client reached this server on, which the sign-in lands back on.
    const base = `http://${request.headers.host ?? ''}`
    const answer = await authorize({
      em: deps.em,
      connector,
      values: { ...connector.values, ...strings(fields.values) },
      baseUrl: base,
    })

    if (!answer.ok) {
      throw new RefusalError(CONFLICT, 'sign_in_failed', { reason: answer.reason })
    }

    return { url: answer.url }
  })
}
