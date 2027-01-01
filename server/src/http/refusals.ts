// The server sends a code. The client turns that code into words.
const CODES = [
  'field_required',
  'field_not_id',
  'no_such_folder',
  'no_such_connector',
  'no_such_agent',
  'unknown_provider',
  'unknown_source',
  'connector_refused',
  'sign_in_failed',
  'file_not_image',
  'file_too_large',
  'no_such_file',
  'no_such_document',
  'folder_cycle',
  'position_not_number',
  'agent_busy',
  'agent_not_set_up',
  'internal',
] as const

export type Code = (typeof CODES)[number]

export type Params = Record<string, string>

const CODE_SET = new Set<string>(CODES)

export function isCode(value: string): value is Code {
  return CODE_SET.has(value)
}
