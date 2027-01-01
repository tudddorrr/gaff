import type { EntityManager } from '@mikro-orm/sql'
import type {
  OAuthClientInformationContext,
  OAuthClientMetadata,
  OAuthClientProvider,
  OAuthDiscoveryState,
  StoredOAuthClientInformation,
  StoredOAuthTokens,
} from '@modelcontextprotocol/client'
import { randomBytes } from 'node:crypto'
import type { ConnectorId } from '../../db/ids.ts'
import type { Row, Values } from './row.ts'
import { Connector } from '../../db/entities/Connector.ts'
import { writeKeys } from './row.ts'

// A sign-in the browser never finishes is forgotten after this, so a stale code cannot land.
const PENDING_MS = 60 * 1000

// A row that predates a stored redirect URI only ever refreshes, and a refresh carries no
// redirect URI, so a placeholder keeps the client metadata valid.
const PLACEHOLDER_REDIRECT = 'http://127.0.0.1/oauth/callback'

// The sign-in in flight for one connector: the verifier and discovery state the SDK needs when
// the browser lands back on this device.
type Flow = {
  connector: ConnectorId
  baseUrl: string
  state?: string
  verifier?: string
  discovery?: OAuthDiscoveryState
  url?: string
  at: number
}

const flows = new Map<ConnectorId, Flow>()

function live(flow: Flow | undefined): Flow | undefined {
  if (flow === undefined || Date.now() - flow.at > PENDING_MS) {
    return undefined
  }

  return flow
}

export function flowOf(id: ConnectorId): Flow | undefined {
  return live(flows.get(id))
}

export function flowByState(state: string): Flow | undefined {
  for (const flow of flows.values()) {
    if (live(flow) !== undefined && flow.state === state) {
      return flow
    }
  }

  return undefined
}

export function dropFlow(id: ConnectorId): void {
  flows.delete(id)
}

function flowFor(id: ConnectorId, baseUrl: string): Flow {
  const held = live(flows.get(id))
  const flow = held ?? { connector: id, baseUrl, at: Date.now() }

  flow.at = Date.now()
  flows.set(id, flow)

  return flow
}

// The SDK's view of one connector row: the tokens and client it stores in the row's values, and
// the verifier and discovery state of a sign-in in flight in memory.
export function oauthProvider(em: EntityManager, row: Row, baseUrl: string): OAuthClientProvider {
  const redirectUri = baseUrl === '' ? PLACEHOLDER_REDIRECT : `${baseUrl}/oauth/callback`
  const flow = flowFor(row.id, baseUrl)
  const save = (keys: Record<string, string>) => {
    row.values = { ...row.values, ...keys }

    return writeKeys(em, row.id, keys)
  }
  // Another call on the same connector may have refreshed the tokens since this one loaded the
  // row, so the read goes to the row rather than to the copy this provider was made with.
  const fresh = async (): Promise<Values> => {
    const held = await em.fork().findOne(Connector, { id: row.id })

    return held === null ? row.values : held.values
  }

  const metadata: OAuthClientMetadata = {
    client_name: 'Gaff',
    redirect_uris: [redirectUri],
    grant_types: ['authorization_code', 'refresh_token'],
    response_types: ['code'],
    token_endpoint_auth_method: 'none',
    application_type: 'native',
  }

  return {
    redirectUrl: redirectUri,
    clientMetadata: metadata,
    state() {
      const state = randomBytes(16).toString('base64url')

      flow.state = state

      return state
    },
    async clientInformation() {
      const values = await fresh()
      const clientId = values.client_id ?? ''

      if (clientId === '') {
        return undefined
      }

      return {
        client_id: clientId,
        ...(values.client_issuer ? { issuer: values.client_issuer } : null),
      }
    },
    async saveClientInformation(
      info: StoredOAuthClientInformation,
      _ctx?: OAuthClientInformationContext,
    ) {
      await save({
        client_id: info.client_id,
        client_issuer: info.issuer ?? '',
      })
    },
    async tokens() {
      const values = await fresh()
      const access = values.access_token ?? ''

      if (access === '') {
        return undefined
      }

      return {
        access_token: access,
        token_type: 'Bearer',
        ...(values.refresh_token ? { refresh_token: values.refresh_token } : null),
        ...(values.token_scope ? { scope: values.token_scope } : null),
        ...(values.token_issuer ? { issuer: values.token_issuer } : null),
      }
    },
    async saveTokens(tokens: StoredOAuthTokens) {
      await save({
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token ?? '',
        token_scope: tokens.scope ?? '',
        token_issuer: tokens.issuer ?? '',
        reconnect: '',
      })
    },
    async invalidateCredentials(kind) {
      if (kind === 'client') {
        await save({ client_id: '', client_issuer: '' })
      }

      if (kind === 'tokens' || kind === 'all') {
        await save({ access_token: '', refresh_token: '', reconnect: 'true' })
      }
    },
    redirectToAuthorization(url) {
      flow.url = url.href
    },
    saveCodeVerifier(verifier) {
      flow.verifier = verifier
    },
    codeVerifier() {
      return flow.verifier ?? ''
    },
    saveDiscoveryState(discovery) {
      flow.discovery = discovery
    },
    discoveryState() {
      return flow.discovery
    },
  }
}
