import { z } from 'zod'
import type { Settings } from '../agent/agents.ts'
import { knownProvider } from '../agent/provider.ts'
import { parse, providerField, text, words } from './fields.ts'
import { BAD_REQUEST, RefusalError } from './reply.ts'

// The form is the only writer, so every field arrives at once. The key is the one a stored agent
// may leave out, because the form opens it blank and an empty box keeps the key it holds.
export function agentSettings(raw: unknown, stored: { hasKey: boolean } | null): Settings {
  const fields = parse(
    raw,
    z.object({
      provider: providerField,
      name: text,
      model: text,
      instructions: words,
      effort: words,
      key: z.string().nullable().optional().catch(undefined),
    }),
  )
  const provider = knownProvider(fields.provider)

  if (provider === null) {
    throw new RefusalError(BAD_REQUEST, 'unknown_provider')
  }

  const settings: Settings = {
    provider: provider.id,
    name: fields.name,
    model: fields.model,
    instructions: fields.instructions,
    effort: fields.effort,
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
    throw new RefusalError(BAD_REQUEST, 'field_required', { field: 'key' })
  }

  return settings
}
