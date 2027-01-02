import { z } from 'zod'
import type { Params } from './refusals.ts'
import { asId } from '../db/ids.ts'
import { isObj } from '../json.ts'
import { isCode } from './refusals.ts'
import { BAD_REQUEST, RefusalError } from './reply.ts'

// A required string box. The issue's path names the field, and its message is the refusal code.
export const text = z.string({ error: 'field_required' }).trim().min(1, { error: 'field_required' })

export function idField<K extends string>() {
  return z.string({ error: 'field_not_id' }).transform((raw, ctx) => {
    try {
      return asId<K>(raw)
    } catch {
      ctx.addIssue({ code: 'custom', message: 'field_not_id' })
      return z.NEVER
    }
  })
}

export const position = z
  .number({ error: 'position_not_number' })
  .refine((value) => Number.isFinite(value), { error: 'position_not_number' })

export const words = z
  .unknown()
  .optional()
  .transform((value) => (typeof value === 'string' && value.trim() !== '' ? value.trim() : null))

export const providerField = z.string().optional().catch(undefined)

export const valueFields = z.record(z.string(), z.unknown()).optional().catch(undefined)

export function parse<T>(raw: unknown, schema: z.ZodType<T>): T {
  const parsed = schema.safeParse(isObj(raw) ? raw : {})

  if (!parsed.success) {
    throw refusalOf(parsed.error)
  }

  return parsed.data
}

function refusalOf(error: z.ZodError): RefusalError {
  const issue = error.issues[0]
  const message = issue?.message ?? ''
  const code = isCode(message) ? message : 'field_required'
  const field = issue?.path.map(String).join('.') ?? ''
  const params: Params = code === 'field_required' || code === 'field_not_id' ? { field } : {}

  return new RefusalError(BAD_REQUEST, code, params)
}
