import { BAD_REQUEST, Refusal } from './reply.ts'

// A row that moves keeps its place unless the request names a new one.
export function placed(fields: Record<string, unknown>, current: number): number {
  if (!('position' in fields)) {
    return current
  }

  const position = fields.position

  if (typeof position !== 'number' || !Number.isFinite(position)) {
    throw new Refusal(BAD_REQUEST, 'position_not_number')
  }

  return position
}
