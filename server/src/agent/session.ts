import type { DocumentId } from '../db/ids.ts'

// The console gateway reads a session to route a conversation. Nothing else is told about one.
const GATEWAY = 'opencode.ai'

function host(baseUrl: string): string | null {
  try {
    return new URL(baseUrl).hostname
  } catch {
    return null
  }
}

/// A stable session per document, for the one endpoint that asks for it.
export function sessionHeaders(baseUrl: string, document: DocumentId): Record<string, string> {
  if (host(baseUrl) !== GATEWAY) {
    return {}
  }

  return { 'x-opencode-session': `ses_${document.replaceAll('-', '')}` }
}
