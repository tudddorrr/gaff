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
export type AgentProfileId = Id<'AgentProfile'>
export type AgentRunId = Id<'AgentRun'>
export type ExternalResourceId = Id<'ExternalResource'>
export type AgentEditSourceId = Id<'AgentEditSource'>
export type AgentEditRefId = NumId<'AgentEditRef'>

export type DocumentUpdateId = NumId<'DocumentUpdate'>
export type ActivityId = NumId<'Activity'>

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i

export function newId<K extends string>(): Id<K> {
  return randomUUID() as Id<K>
}

export function asId<K extends string>(raw: string): Id<K> {
  if (!UUID.test(raw)) {
    throw new Error(`not an id: ${raw}`)
  }

  return raw as Id<K>
}

export function asNumId<K extends string>(raw: number): NumId<K> {
  return raw as NumId<K>
}
