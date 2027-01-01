import { customService } from './custom.ts'
import { trelloService } from './trello.ts'

export type Field = {
  // The key this field's value sits under in `connector.values`.
  name: string
  label: string
  secret: boolean
  // The example the box shows while it stands empty, or empty when it shows none.
  placeholder: string
}

export type Service = {
  id: Source
  label: string
  // The example the name box shows while it stands empty.
  placeholder: string
  fields: Array<Field>
  // The address a new row starts on, or empty when the person types it.
  presetUrl: string
  // The link a stored id turns back into, when the service has one.
  linkFor?: (externalId: string) => string | null
}

export const SOURCES = ['trello', 'mcp'] as const

export type Source = (typeof SOURCES)[number]

export const SERVICES: Record<Source, Service> = {
  trello: trelloService,
  mcp: customService,
}

// The address a new row of this service starts on, or empty when the person types it.
export function presetUrl(source: Source): string {
  return SERVICES[source].presetUrl
}

// A row written by another build carries a service this one does not know, and no read can use it.
export function knownSource(raw: string): Source | null {
  return SOURCES.find((source) => source === raw) ?? null
}

// The one place a source turns an id back into a link, so the agent never spells a url of its own.
// A url is its own link, whatever the source; anything else is the service's own rule.
export function linkFor(source: string, externalId: string): string | null {
  if (/^https?:\/\//i.test(externalId)) {
    return externalId
  }

  const known = knownSource(source)

  return known === null ? null : (SERVICES[known].linkFor?.(externalId) ?? null)
}
