import type { Settings } from '../agent/agents.ts'
import { knownProvider } from '../agent/provider.ts'
import { BAD_REQUEST, Refusal, body, required } from './reply.ts'

// The form is the only writer, so every field arrives at once. The key is the one a stored agent
// may leave out, because the form opens it blank and an empty box keeps the key it holds.
export function agentSettings(raw: unknown, stored: { hasKey: boolean } | null): Settings {
  const fields = body(raw)
  const provider = knownProvider(fields.provider)

  if (provider === null) {
    throw new Refusal(BAD_REQUEST, 'unknown_provider')
  }

  const settings: Settings = {
    provider: provider.id,
    name: required(fields.name, 'name'),
    model: required(fields.model, 'model'),
    instructions: words(fields.instructions),
    effort: words(fields.effort),
  }

  if (typeof fields.key === 'string' && fields.key.trim() !== '') {
    settings.key = fields.key.trim()

    return settings
  }

  // A key goes only from an agent that holds one, and an agent that holds none needs one here.
  if (fields.key === null && stored !== null) {
    settings.key = null

    return settings
  }

  if (stored === null || !stored.hasKey) {
    throw new Refusal(BAD_REQUEST, 'field_required', { field: 'key' })
  }

  return settings
}

function words(value: unknown): string | null {
  return typeof value === 'string' && value.trim() !== '' ? value.trim() : null
}
