import type { FastifyInstance } from 'fastify'
import type { Settings } from '../../agent/profile.ts'
import type { Deps } from '../deps.ts'
import { readProfile, writeProfile } from '../../agent/profile.ts'
import { BAD_REQUEST, Refusal, body, required } from '../reply.ts'

// The one path the run appends to a base URL. A person who pastes a whole endpoint gets its base.
const CHAT_PATH = /\/chat\/completions\/?$/

// The URL a run calls has to be one, or every run fails later with a worse message.
function url(value: unknown, field: string): string | null {
  if (value === null || value === undefined || value === '') {
    return null
  }

  if (typeof value !== 'string') {
    throw new Refusal(BAD_REQUEST, 'field_not_url', { field })
  }

  try {
    const parsed = new URL(value.trim())

    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
      throw new Error(parsed.protocol)
    }

    return parsed.toString().replace(CHAT_PATH, '').replace(/\/$/, '')
  } catch {
    throw new Refusal(BAD_REQUEST, 'field_not_url', { field })
  }
}

function words(value: unknown, current: string): string {
  if (typeof value !== 'string') {
    return current
  }

  return value.trim()
}

export function register(app: FastifyInstance, deps: Deps) {
  app.patch('/agent-profile', async (request) => {
    const fields = body(request.body)
    const current = await readProfile(deps.em, deps.owner)
    const settings: Settings = {
      displayName:
        fields.displayName === undefined
          ? current.displayName
          : required(fields.displayName, 'displayName'),
      instructions:
        fields.instructions === null
          ? null
          : words(fields.instructions, current.instructions ?? '') || null,
      model: words(fields.model, current.model),
      baseUrl: 'baseUrl' in fields ? url(fields.baseUrl, 'baseUrl') : current.baseUrl,
    }

    // A blank key keeps the stored one, so the dialog never has to hand the key back.
    if (typeof fields.key === 'string' && fields.key.trim() !== '') {
      settings.key = fields.key.trim()
    }

    if (fields.key === null) {
      settings.key = null
    }

    return { profile: await writeProfile(deps.em, deps.owner, settings) }
  })
}
