import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { check } from '../../connectors/check.ts'
import { writeKeys } from '../../connectors/mcp/row.ts'
import { strings } from '../../json.ts'
import { parse, valueFields } from '../fields.ts'
import { connectorOf } from '../find.ts'
import { CONFLICT, RefusalError, pathId } from '../reply.ts'

// A check runs before a row is saved, so the boxes it holds are the ones it sends, not the stored
// ones. It answers what the server needs: connected, a sign-in the dialog can start, or a refusal.
export function register(app: FastifyInstance, deps: Deps) {
  app.post<{ Params: { id: string } }>('/connectors/:id/check', async (request) => {
    const scoped = deps.em.fork()
    const id = pathId<'Connector'>(request.params.id, 'no_such_connector')
    const connector = await connectorOf(scoped, id)
    const fields = parse(request.body, z.object({ values: valueFields }))
    const answer = await check({
      em: deps.em,
      id,
      source: connector.source,
      values: { ...connector.values, ...strings(fields.values) },
    })

    switch (answer.kind) {
      case 'connected':
        if (answer.save !== undefined) {
          await writeKeys(deps.em, id, answer.save)
        }

        return { ok: true, connected: true, auth: answer.auth }
      case 'signing':
        return {
          ok: true,
          connected: false,
          auth: answer.auth,
          field: answer.field,
          header: answer.header,
        }
      default:
        throw new RefusalError(CONFLICT, 'connector_refused', {
          status: String(answer.status),
          field: answer.field,
          reconnect: answer.reconnect ? 'true' : '',
        })
    }
  })
}
