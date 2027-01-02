import type { EntityManager } from '@mikro-orm/sql'
import { auth } from '@modelcontextprotocol/client'
import type { JsonObject } from '../../json.ts'
import type { Values } from './row.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { arr } from '../../json.ts'
import { dropFlow, flowByState, flowOf, oauthProvider } from './oauth-provider.ts'
import { fetchJson, probe } from './probe.ts'
import { writeKeys } from './row.ts'

// The read-only scopes a server offers, so a connector reads and never writes.
function readScope(resource: JsonObject | null): string {
  return arr(resource?.scopes_supported)
    .filter((one): one is string => typeof one === 'string' && !/write/i.test(one))
    .join(' ')
}

// Starts a browser sign-in: asks the server what it needs, lets the SDK discover the sign-in and
// register this app, and answers the url the browser goes to. A failure names its own reason,
// which the dialog words.
export async function authorize({
  em,
  connector,
  values,
  baseUrl,
}: {
  em: EntityManager
  connector: Connector
  values: Values
  baseUrl: string
}): Promise<{ ok: true; url: string } | { ok: false; reason: 'no_sign_in' | 'refused' }> {
  const url = (values.url ?? '').trim()
  const found = await probe(url)

  if (found.kind !== 'oauth') {
    return { ok: false, reason: 'no_sign_in' }
  }

  const resource = await fetchJson(found.metadata)
  const redirectUri = `${baseUrl}/oauth/callback`

  // The loopback port changes between boots, so a client registered for another address is
  // registered again for this one.
  const moved = (connector.values.redirect_uri ?? '') !== redirectUri

  // The row holds the sign-in's kind from the start, so a check that lands mid-sign-in asks for
  // the sign-in again rather than passing for a connected row.
  connector.values = {
    ...connector.values,
    ...values,
    url,
    auth: 'oauth',
    ...(moved ? { client_id: '', client_issuer: '' } : null),
  }

  await writeKeys(em, connector.id, {
    url,
    auth: 'oauth',
    ...(moved ? { client_id: '', client_issuer: '' } : null),
  })

  const provider = oauthProvider(em, connector, baseUrl)

  try {
    const result = await auth(provider, {
      serverUrl: url,
      scope: readScope(resource),
      resourceMetadataUrl: new URL(found.metadata),
    })

    if (result !== 'REDIRECT') {
      return { ok: false, reason: 'no_sign_in' }
    }
  } catch {
    return { ok: false, reason: 'refused' }
  }

  const flow = flowOf(connector.id)

  if (flow?.url === undefined) {
    return { ok: false, reason: 'no_sign_in' }
  }

  return { ok: true, url: flow.url }
}

// Finishes the sign-in the browser came back with, writes the tokens on the row and maps the
// server's tools, so a read can go out the moment the dialog closes.
export async function completeAuth({
  em,
  code,
  state,
  iss,
}: {
  em: EntityManager
  code: string
  state: string
  iss?: string
}): Promise<{ ok: true } | { ok: false; said: string }> {
  const flow = flowByState(state)

  if (flow === undefined) {
    return { ok: false, said: 'This sign-in is no longer open. Connect again.' }
  }

  const connector = await em.fork().findOne(Connector, { id: flow.connector })

  if (connector === null) {
    return { ok: false, said: 'The connector this sign-in belongs to is gone.' }
  }

  const provider = oauthProvider(em, connector, flow.baseUrl)

  try {
    await auth(provider, {
      serverUrl: (connector.values.url ?? '').trim(),
      authorizationCode: code,
      iss,
    })
  } catch {
    return { ok: false, said: 'The sign-in did not finish. Connect again.' }
  }

  dropFlow(connector.id)

  return { ok: true }
}
