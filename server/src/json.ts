// Narrow readers for the untyped JSON a request or a server answers with.

export type Json = string | number | boolean | null | Array<Json> | { [key: string]: Json }

export type JsonObject = { [key: string]: Json }

export function isObj(value: unknown): value is JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

export function str(value: unknown): string {
  return typeof value === 'string' ? value : ''
}

export function arr(value: unknown): Array<unknown> {
  return Array.isArray(value) ? value : []
}

export function strings(value: unknown): Record<string, string> {
  const out: Record<string, string> = {}

  if (isObj(value)) {
    for (const [key, held] of Object.entries(value)) {
      if (typeof held === 'string') {
        out[key] = held
      }
    }
  }

  return out
}

function isJson(value: unknown): value is Json {
  if (
    value === null ||
    typeof value === 'string' ||
    typeof value === 'number' ||
    typeof value === 'boolean'
  ) {
    return true
  }

  if (Array.isArray(value)) {
    return value.every(isJson)
  }

  if (typeof value === 'object') {
    return Object.values(value).every(isJson)
  }

  return false
}

export function parseJson(text: string): Json | undefined {
  try {
    const value: unknown = JSON.parse(text)
    return isJson(value) ? value : undefined
  } catch {
    return undefined
  }
}
