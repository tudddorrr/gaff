import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { models } from '../../agent/catalog.ts'
import { knownProvider } from '../../agent/provider.ts'
import { parse, providerField } from '../fields.ts'
import { BAD_REQUEST, RefusalError } from '../reply.ts'

// The catalog a form offers, read when the form asks. A device with no network answers with the
// last catalog it kept, or none at all.
export function register(app: FastifyInstance, _deps: Deps) {
  app.get('/agent-models', async (request) => {
    const query = parse(request.query, z.object({ provider: providerField }))
    const provider = knownProvider(query.provider)

    if (provider === null) {
      throw new RefusalError(BAD_REQUEST, 'unknown_provider')
    }

    return { models: await models(provider.id) }
  })
}
