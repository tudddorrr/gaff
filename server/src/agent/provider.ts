export type ProviderId = 'opencode-go'

export type Provider = {
  id: ProviderId
  name: string
  // The base a run calls. The SDK appends /chat/completions.
  api: string
  // The page a person signs in on to make a key.
  console: string
}

// A test points the run at its own stub, so the gateway is the one thing a device may override.
// Nothing a person sees or edits reads it.
const API = process.env.GAFF_MODEL_API ?? ''

export const PROVIDERS: Array<Provider> = [
  {
    id: 'opencode-go',
    name: 'OpenCode Go',
    api: 'https://opencode.ai/inference/go/openai/v1',
    console: 'https://opencode.ai/console',
  },
]

export function knownProvider(raw: unknown): Provider | null {
  return PROVIDERS.find((one) => one.id === raw) ?? null
}

// The base a stored agent calls, or null when this build does not know its provider.
export function apiOf(provider: string): string | null {
  const known = knownProvider(provider)

  if (known === null) {
    return null
  }

  return API === '' ? known.api : API
}
