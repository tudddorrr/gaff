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
export class RefusalError extends Error {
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

// A malformed id in a path names no row, and answers like an unknown one.
export function pathId<K extends string>(value: string, code: Code): Id<K> {
  try {
    return asId<K>(value)
  } catch {
    throw new RefusalError(NOT_FOUND, code)
  }
}
