import type { JsonObject } from '../../json.ts'
import { arr, isObj } from '../../json.ts'

const TIMEOUT_MS = 10_000

// What an unauthenticated probe learned about a server.
export type Probe =
  | { kind: 'none'; server: string }
  | { kind: 'oauth'; metadata: string; servers: Array<string> }
  | { kind: 'token'; header: string; scheme: string }
  | { kind: 'header'; header: string; scheme: string }
  | { kind: 'refused'; status: number }
  | { kind: 'unreachable' }

export async function fetchJson(url: string): Promise<JsonObject | null> {
  try {
    const response = await fetch(url, {
      headers: { accept: 'application/json' },
      signal: AbortSignal.timeout(TIMEOUT_MS),
    })

    if (!response.ok) {
      return null
    }

    const text = await response.text()
    let answer: unknown

    try {
      answer = JSON.parse(text) as unknown
    } catch {
      return null
    }

    return isObj(answer) ? answer : null
  } catch {
    return null
  }
}

// Asks the server what it needs, without any credentials, so the dialog never asks the person to
// pick an auth kind.
export async function probe(url: string): Promise<Probe> {
  if (!/^https?:\/\//i.test(url)) {
    return { kind: 'unreachable' }
  }

  try {
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        accept: 'application/json, text/event-stream',
      },
      body: JSON.stringify({
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: {
          protocolVersion: '2025-06-18',
          capabilities: {},
          clientInfo: { name: 'Gaff', version: '1' },
        },
      }),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    })

    if (response.ok) {
      return { kind: 'none', server: '' }
    }

    if (response.status !== 401) {
      return { kind: 'refused', status: response.status }
    }

    const challenge = response.headers.get('www-authenticate') ?? ''
    const metadata = /resource_metadata="([^"]+)"/i.exec(challenge)?.[1]

    if (metadata !== undefined) {
      const doc = await fetchJson(metadata)
      const servers = arr(doc?.authorization_servers).filter(
        (one): one is string => typeof one === 'string' && one !== '',
      )

      if (servers.length > 0) {
        return { kind: 'oauth', metadata, servers }
      }
    }

    const scheme = /^([^\s,]+)/.exec(challenge.trim())?.[1] ?? ''

    if (scheme.toLowerCase() === 'bearer') {
      return { kind: 'token', header: 'authorization', scheme: 'Bearer' }
    }

    if (scheme !== '') {
      return { kind: 'header', header: scheme.toLowerCase(), scheme: '' }
    }

    return { kind: 'token', header: 'authorization', scheme: 'Bearer' }
  } catch {
    return { kind: 'unreachable' }
  }
}
