import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { models } from '../../agent/catalog.ts'
import { knownProvider } from '../../agent/provider.ts'
import { BAD_REQUEST, Refusal } from '../reply.ts'

// The catalog a form offers, read when the form asks. A device with no network answers with the
// last catalog it kept, or none at all.
export function register(app: FastifyInstance, _deps: Deps) {
  app.get('/agent-models', async (request) => {
    const provider = knownProvider((request.query as Record<string, unknown>).provider)

    if (provider === null) {
      throw new Refusal(BAD_REQUEST, 'unknown_provider')
    }

    return { models: await models(provider.id) }
  })
}
