import type { Id } from '../db/ids.ts'
import type { Code, Params } from './refusals.ts'
import { asId } from '../db/ids.ts'

export const BAD_REQUEST = 400
export const NOT_FOUND = 404
export const PAYLOAD_TOO_LARGE = 413
export const CONFLICT = 409
export const CREATED = 201
export const ACCEPTED = 202
export const NO_CONTENT = 204
export const INTERNAL = 500

// A refusal the route made on purpose. `app.ts` turns it into the answer.
export class Refusal extends Error {
  readonly status: number
  readonly code: Code
  readonly params: Params

  constructor(status: number, code: Code, params: Params = {}) {
    super(code)
    this.status = status
    this.code = code
    this.params = params
  }
}

export function body(raw: unknown): Record<string, unknown> {
  return typeof raw === 'object' && raw !== null ? (raw as Record<string, unknown>) : {}
}

export function required(value: unknown, field: string): string {
  const trimmed = typeof value === 'string' ? value.trim() : ''

  if (trimmed === '') {
    throw new Refusal(BAD_REQUEST, 'field_required', { field })
  }

  return trimmed
}

// A malformed id in a body names no row, and answers like a missing field.
export function bodyId<K extends string>(value: unknown, field: string): Id<K> {
  return parseId<K>(value, BAD_REQUEST, 'field_not_id', { field })
}

// A malformed id in a path names no row, and answers like an unknown one.
export function pathId<K extends string>(value: unknown, code: Code): Id<K> {
  return parseId<K>(value, NOT_FOUND, code)
}

function parseId<K extends string>(
  value: unknown,
  status: number,
  code: Code,
  params: Params = {},
): Id<K> {
  if (typeof value !== 'string') {
    throw new Refusal(status, code, params)
  }

  try {
    return asId<K>(value)
  } catch {
    throw new Refusal(status, code, params)
  }
}
