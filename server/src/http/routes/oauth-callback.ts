import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { completeAuth } from '../../connectors/mcp/sign-in.ts'
import { parse } from '../fields.ts'

function page(sentence: string): string {
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Gaff</title></head><body style="font-family: system-ui; margin: 4rem auto; max-width: 30rem"><p>${sentence}</p></body></html>`
}

// Where a browser sign-in lands.
export function register(app: FastifyInstance, deps: Deps) {
  app.get('/oauth/callback', async (request, reply) => {
    const query = parse(
      request.query,
      z.object({
        code: z.string().catch(''),
        state: z.string().catch(''),
        iss: z.string().optional().catch(undefined),
      }),
    )
    const code = query.code
    const state = query.state
    const iss = query.iss
    const answer = await completeAuth({ em: deps.em, code, state, iss })

    reply.header('content-type', 'text/html; charset=utf-8')

    return answer.ok
      ? reply.code(200).send(page('Sign-in finished. You can close this tab and go back to Gaff.'))
      : reply.code(400).send(page(answer.said))
  })
}
