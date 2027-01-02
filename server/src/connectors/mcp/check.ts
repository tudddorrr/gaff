import type { EntityManager } from '@mikro-orm/sql'
import type { ConnectorId } from '../../db/ids.ts'
import type { Row, Values } from './row.ts'
import { statusOf, withClient } from './client.ts'
import { probe } from './probe.ts'

// What a check concluded: the values answer, or the server wants a sign-in the dialog can start,
// or the server refused what the boxes held.
type AuthKind = 'none' | 'oauth' | 'token' | 'header'

function authKind(value: string | undefined): AuthKind {
  return value === 'oauth' || value === 'token' || value === 'header' ? value : 'none'
}

export type Checked =
  | {
      kind: 'connected'
      auth: AuthKind
      // Keys the probe learned, which the route records on the row.
      save?: Values
    }
  | { kind: 'signing'; auth: 'oauth' | 'token' | 'header'; field: string; header: string }
  | { kind: 'refused'; status: number; field: string; reconnect: boolean }

// Whether the values answer, and what the server needs when they do not. A row that never
// learned the server's kind gets its answer from a probe, and the kind rides back as `save` for
// the route to record.
export async function checkMcp(
  em: EntityManager,
  id: ConnectorId,
  values: Values,
): Promise<Checked> {
  const url = (values.url ?? '').trim()

  if (!/^https?:\/\//i.test(url)) {
    return { kind: 'refused', status: 0, field: 'url', reconnect: false }
  }

  const row: Row = { id, values: { ...values } }
  let save: Values | undefined

  if (row.values.auth === undefined) {
    const found = await probe(url)

    if (found.kind === 'oauth') {
      return { kind: 'signing', auth: 'oauth', field: '', header: '' }
    }

    if (found.kind === 'token' || found.kind === 'header') {
      // The token box holds nothing yet, so the dialog learns only which box to draw.
      if ((row.values.token ?? '') === '') {
        return { kind: 'signing', auth: found.kind, field: 'token', header: found.header }
      }

      save =
        found.kind === 'token'
          ? { auth: 'token', header: found.header, scheme: found.scheme }
          : { auth: 'header', header: found.header, scheme: '' }

      Object.assign(row.values, save)
    } else if (found.kind === 'none') {
      save = { auth: 'none' }
    } else {
      return {
        kind: 'refused',
        status: found.kind === 'refused' ? found.status : 0,
        field: '',
        reconnect: false,
      }
    }
  }

  // A sign-in that has not finished yet asks for the next step instead of passing for a
  // connected row, because authorize writes the kind onto the row before the browser lands.
  if (row.values.auth === 'oauth' && (row.values.access_token ?? '') === '') {
    if (row.values.reconnect === 'true') {
      return { kind: 'refused', status: 401, field: '', reconnect: true }
    }

    return { kind: 'signing', auth: 'oauth', field: '', header: '' }
  }

  if (
    (row.values.auth === 'token' || row.values.auth === 'header') &&
    (row.values.token ?? '') === ''
  ) {
    return {
      kind: 'signing',
      auth: row.values.auth,
      field: 'token',
      header: row.values.header ?? 'authorization',
    }
  }

  try {
    await withClient(em, row, () => undefined)
  } catch (error) {
    const status = statusOf(error)

    if (status === 401) {
      // A sign-in whose refresh was refused has had its tokens cleared and its reconnect marked.
      if (row.values.auth === 'oauth') {
        return {
          kind: 'refused',
          status: 401,
          field: '',
          reconnect: row.values.reconnect === 'true',
        }
      }

      return { kind: 'refused', status: 401, field: 'token', reconnect: false }
    }

    return { kind: 'refused', status, field: '', reconnect: false }
  }

  return {
    kind: 'connected',
    auth: authKind(row.values.auth),
    save,
  }
}
