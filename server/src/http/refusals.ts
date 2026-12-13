// The server sends a code. The client turns that code into words.
export type Code =
  | 'field_required'
  | 'field_not_id'
  | 'no_such_folder'
  | 'no_such_connector'
  | 'no_such_agent'
  | 'unknown_provider'
  | 'unknown_source'
  | 'connector_refused'
  | 'no_such_document'
  | 'folder_cycle'
  | 'position_not_number'
  | 'agent_busy'
  | 'agent_not_set_up'
  | 'internal'

export type Params = Record<string, string>

type Sentence = (params: Params) => string

// One home for the server's English. A client shows its own words for the code.
const SENTENCES: Record<Code, Sentence> = {
  field_required: ({ field }) => `${field} is required`,
  field_not_id: ({ field }) => `${field} is not an id`,
  no_such_folder: () => 'no such folder',
  no_such_connector: () => 'no such connector',
  no_such_agent: () => 'no such agent',
  unknown_provider: ({ provider }) => `${provider} is not a provider`,
  unknown_source: ({ source }) => `${source} is not a service`,
  connector_refused: ({ status }) => `the service answered ${status}`,
  no_such_document: () => 'no such document',
  folder_cycle: () => 'a folder cannot move inside itself',
  position_not_number: () => 'position must be a number',
  agent_busy: () => 'an agent is already working on this document',
  agent_not_set_up: () => 'this device has no agent model and key',
  internal: () => 'the request failed',
}

export function sentence(code: Code, params: Params): string {
  return SENTENCES[code](params)
}
