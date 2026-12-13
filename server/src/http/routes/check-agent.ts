import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { storedKey } from '../../agent/agents.ts'
import { apiOf, knownProvider } from '../../agent/provider.ts'
import { checkHeaders } from '../../agent/session.ts'
import { BAD_REQUEST, Refusal, body, required } from '../reply.ts'

const PROBE_MS = 10000
// One turn of one token is enough to learn whether the gateway takes the model and the key.
const PROBE = 'ping'

export type Check = { ok: true } | { refused: { status: string } } | { unreachable: true }

async function probe(
  provider: string,
  api: string,
  agent: string,
  model: string,
  key: string,
): Promise<Check> {
  try {
    const response = await fetch(`${api}/chat/completions`, {
      method: 'POST',
      headers: {
        ...checkHeaders(provider, agent),
        'content-type': 'application/json',
        authorization: `Bearer ${key}`,
      },
      body: JSON.stringify({
        model,
        messages: [{ role: 'user', content: PROBE }],
        max_tokens: 1,
      }),
      signal: AbortSignal.timeout(PROBE_MS),
    })

    return response.ok ? { ok: true } : { refused: { status: String(response.status) } }
  } catch {
    return { unreachable: true }
  }
}

// Asks the gateway whether the model and key answer, before anything is saved.
export function register(app: FastifyInstance, deps: Deps) {
  app.post('/agent-check', async (request) => {
    const fields = body(request.body)
    const provider = knownProvider(fields.provider)

    if (provider === null) {
      throw new Refusal(BAD_REQUEST, 'unknown_provider')
    }

    const model = required(fields.model, 'model')
    const typed = typeof fields.key === 'string' ? fields.key.trim() : ''
    // A blank box stands for the key the agent already holds, so the form never carries it back.
    const key = typed === '' ? await storedKey(deps.em, deps.owner, fields.id) : typed

    if (key === '') {
      throw new Refusal(BAD_REQUEST, 'field_required', { field: 'key' })
    }

    const api = apiOf(provider.id) ?? provider.api
    // A check of an agent that is not saved yet still needs a session, so it takes its own name.
    const named = typeof fields.id === 'string' ? fields.id : 'check'

    return { result: await probe(provider.id, api, named, model, key) }
  })
}
