import type { Provider } from '../agent/provider.ts'
import type { Agent } from '../db/entities/Agent.ts'
import type { Connector } from '../db/entities/Connector.ts'
import type { Document } from '../db/entities/Document.ts'
import type { Folder } from '../db/entities/Folder.ts'
import type { AgentId, ConnectorId, DocumentId, FolderId } from '../db/ids.ts'

export type AgentView = {
  id: AgentId
  provider: string
  name: string
  instructions: string | null
  model: string
  effort: string | null
  hasKey: boolean
}

export type ProviderView = {
  id: string
  name: string
  console: string
}

export type FolderView = {
  id: FolderId
  parentId: FolderId | null
  name: string
  position: number
}

// A connector's fields reach the device's own page, and no other answer carries them.
export type ConnectorView = {
  id: ConnectorId
  source: string
  name: string
  values: Record<string, string>
}

export type DocumentView = {
  id: DocumentId
  title: string
  folderId: FolderId | null
  position: number
}

export function folderView(folder: Folder): FolderView {
  return {
    id: folder.id,
    parentId: folder.parent?.id ?? null,
    name: folder.name,
    position: Number(folder.position),
  }
}

export function connectorView(connector: Connector): ConnectorView {
  return {
    id: connector.id,
    source: connector.source,
    name: connector.name,
    values: connector.values,
  }
}

// The key stays out of every answer. A page learns only whether one is stored.
export function agentView(agent: Agent): AgentView {
  return {
    id: agent.id,
    provider: agent.provider,
    name: agent.name,
    instructions: agent.instructions ?? null,
    model: agent.model,
    effort: agent.effort ?? null,
    hasKey: (agent.keyEnc ?? '') !== '',
  }
}

export function providerView(provider: Provider): ProviderView {
  return { id: provider.id, name: provider.name, console: provider.console }
}

export function documentView(document: Document): DocumentView {
  return {
    id: document.id,
    title: document.title,
    folderId: document.folder?.id ?? null,
    position: Number(document.position),
  }
}
