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
  | 'file_not_image'
  | 'file_too_large'
  | 'no_such_file'
  | 'internal'

export type Params = Record<string, string>
