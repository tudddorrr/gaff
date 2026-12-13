import type { DocumentId } from '../db/ids.ts'

// The OpenCode Go gateway routes a conversation by its session. No other provider reads one.
const SESSION_PROVIDER = 'opencode-go'

function headers(provider: string, session: string): Record<string, string> {
  if (provider !== SESSION_PROVIDER) {
    return {}
  }

  return { 'x-opencode-session': session }
}

// A stable session per document, for the one provider that needs it.
export function sessionHeaders(provider: string, document: DocumentId): Record<string, string> {
  return headers(provider, `ses_${document.replaceAll('-', '')}`)
}

// A check has no document, so a check takes the agent's id as its session and the gateway routes
// it.
export function checkHeaders(provider: string, agent: string): Record<string, string> {
  return headers(provider, `ses_${agent.replaceAll('-', '')}`)
}
