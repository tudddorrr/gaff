import type { EntityManager } from '@mikro-orm/sql'
import type { FetchLike, StreamableHTTPClientTransportOptions } from '@modelcontextprotocol/client'
import {
  Client,
  SdkHttpError,
  StreamableHTTPClientTransport,
  UnauthorizedError,
} from '@modelcontextprotocol/client'
import type { ConnectorId } from '../../db/ids.ts'
import type { Row } from './row.ts'
import { oauthProvider } from './oauth-provider.ts'

const TIMEOUT_MS = 10_000

// Every request the client makes carries a timeout, so a silent server cannot hold a run open.
const timed: FetchLike = (input, init) => {
  const timeout = AbortSignal.timeout(TIMEOUT_MS)
  const signal = init?.signal ? AbortSignal.any([init.signal, timeout]) : timeout

  return fetch(input, { ...init, signal })
}

// The headers a row's own auth asks for, when the server takes a token rather than a sign-in.
function headersFor(values: Record<string, string>): Record<string, string> | null {
  if (values.auth === 'token' && values.token !== undefined) {
    return { authorization: `${values.scheme || 'Bearer'} ${values.token}` }
  }

  if (values.auth === 'header' && values.token !== undefined) {
    return { [values.header || 'x-api-key']: values.token }
  }

  return null
}

// One call at a time per connector. Two reads that both meet an expired token would otherwise
// race the single-use refresh token, and the loser would see a sign-in that looked expired.
const queues = new Map<ConnectorId, Promise<unknown>>()

function serial<T>(id: ConnectorId, work: () => Promise<T>): Promise<T> {
  const previous = queues.get(id) ?? Promise.resolve()
  const run = previous.then(work, work)
  const settled = run.then(
    () => undefined,
    () => undefined,
  )

  queues.set(id, settled)
  void settled.then(() => {
    if (queues.get(id) === settled) {
      queues.delete(id)
    }
  })

  return run
}

// One connected MCP client for a connector row, with its own auth and a timeout on every request.
export function connect(em: EntityManager, row: Row): Promise<Client> {
  return serial(row.id, async () => {
    const options: StreamableHTTPClientTransportOptions = { fetch: timed }

    if (row.values.auth === 'oauth') {
      options.authProvider = oauthProvider(em, row, row.values.redirect_uri ?? '')
    } else {
      const headers = headersFor(row.values)

      if (headers !== null) {
        options.requestInit = { headers }
      }
    }

    const transport = new StreamableHTTPClientTransport(
      new URL((row.values.url ?? '').trim()),
      options,
    )
    const client = new Client({ name: 'Gaff', version: '1' })

    await client.connect(transport)

    return client
  })
}

// Runs work on one connected client and closes it after, so a call never leaks a connection.
export async function withClient<T>(
  em: EntityManager,
  row: Row,
  work: (client: Client) => Promise<T> | T,
): Promise<T> {
  const client = await connect(em, row)

  try {
    return await work(client)
  } finally {
    await client.close().catch(() => {})
  }
}

// The status a failed call answers with, when the failure came from the server rather than from
// the network.
export function statusOf(error: unknown): number {
  if (error instanceof SdkHttpError) {
    return error.status
  }

  if (error instanceof UnauthorizedError) {
    return 401
  }

  return 0
}
