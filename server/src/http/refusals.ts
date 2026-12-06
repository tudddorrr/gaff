// The server sends a code. The client turns that code into words.
export type Code =
  | 'field_required'
  | 'field_not_id'
  | 'no_such_folder'
  | 'no_such_document'
  | 'folder_cycle'
  | 'position_not_number'
  | 'internal'

export type Params = Record<string, string>

type Sentence = (params: Params) => string

// One home for the server's English. A client shows its own words for the code.
const SENTENCES: Record<Code, Sentence> = {
  field_required: ({ field }) => `${field} is required`,
  field_not_id: ({ field }) => `${field} is not an id`,
  no_such_folder: () => 'no such folder',
  no_such_document: () => 'no such document',
  folder_cycle: () => 'a folder cannot move inside itself',
  position_not_number: () => 'position must be a number',
  internal: () => 'the request failed',
}

export function sentence(code: Code, params: Params): string {
  return SENTENCES[code](params)
}
