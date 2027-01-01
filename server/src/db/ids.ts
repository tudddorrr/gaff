import { randomUUID } from 'node:crypto'

declare const kind: unique symbol

export type Id<K extends string> = string & { readonly [kind]: K }
export type NumId<K extends string> = number & { readonly [kind]: K }

export type UserId = Id<'User'>
export type WorkspaceId = Id<'Workspace'>
export type FolderId = Id<'Folder'>
export type DocumentId = Id<'Document'>
export type CommentId = Id<'Comment'>
export type ConnectorId = Id<'Connector'>
export type AgentId = Id<'Agent'>
export type AgentRunId = Id<'AgentRun'>
export type AgentEditSourceId = Id<'AgentEditSource'>
export type AgentEditRefId = NumId<'AgentEditRef'>

export type DocumentUpdateId = NumId<'DocumentUpdate'>
export type ActivityId = NumId<'Activity'>

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i

function isId<K extends string>(raw: string): raw is Id<K> {
  return UUID.test(raw)
}

export function newId<K extends string>(): Id<K> {
  return asId<K>(randomUUID())
}

export function asId<K extends string>(raw: string): Id<K> {
  if (!isId<K>(raw)) {
    throw new Error(`not an id: ${raw}`)
  }

  return raw
}
