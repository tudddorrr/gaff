import type { EntityManager } from '@mikro-orm/sql'
import type { AgentId, UserId } from '../db/ids.ts'
import type { AgentView } from '../http/views.ts'
import type { ProviderId } from './provider.ts'
import { Agent } from '../db/entities/Agent.ts'
import { asId, newId } from '../db/ids.ts'
import { agentView } from '../http/views.ts'
import { apiOf } from './provider.ts'

// What a run needs to call a model. It never leaves this process.
export type Credentials = {
  name: string
  provider: string
  model: string
  effort: string | null
  baseUrl: string
  key: string
  instructions: string | null
}

export type Settings = {
  provider: ProviderId
  name: string
  instructions: string | null
  model: string
  effort: string | null
  // A string sets the key, null clears it, and an absent field keeps it.
  key?: string | null
}

function order(em: EntityManager, owner: UserId): Promise<Array<Agent>> {
  return em.fork().find(Agent, { ownerId: owner }, { orderBy: { createdAt: 'asc' } })
}

export async function listAgents(em: EntityManager, owner: UserId): Promise<Array<AgentView>> {
  return (await order(em, owner)).map(agentView)
}

export async function agentOf(
  em: EntityManager,
  owner: UserId,
  id: AgentId,
): Promise<Agent | null> {
  return em.fork().findOne(Agent, { id, ownerId: owner })
}

// The key as stored, for the device's own page. Every other answer leaves it out.
export async function agentKey(
  em: EntityManager,
  owner: UserId,
  id: AgentId,
): Promise<string | null> {
  const agent = await em.fork().findOne(Agent, { id, ownerId: owner })

  return agent === null ? null : (agent.keyEnc ?? '')
}

// A stored key read back for a check that sends no key of its own.
export async function storedKey(em: EntityManager, owner: UserId, raw: unknown): Promise<string> {
  if (typeof raw !== 'string') {
    return ''
  }

  let id: AgentId

  try {
    id = asId<'Agent'>(raw)
  } catch {
    return ''
  }

  return (await agentKey(em, owner, id)) ?? ''
}

// The first agent in the list is the one a run uses, so the oldest agent answers.
export async function firstAgent(em: EntityManager, owner: UserId): Promise<Credentials | null> {
  const agent = (await order(em, owner))[0]
  const key = agent?.keyEnc ?? ''
  const model = agent?.model ?? ''
  const baseUrl = agent === undefined ? null : apiOf(agent.provider)

  if (agent === undefined || key === '' || model === '' || baseUrl === null) {
    return null
  }

  return {
    name: agent.name,
    provider: agent.provider,
    model,
    effort: agent.effort ?? null,
    baseUrl,
    key,
    instructions: agent.instructions ?? null,
  }
}

export async function createAgent(
  em: EntityManager,
  owner: UserId,
  settings: Settings,
): Promise<AgentView> {
  const scoped = em.fork()
  const now = new Date()
  const agent = scoped.create(Agent, {
    id: newId<'Agent'>(),
    ownerId: owner,
    provider: settings.provider,
    name: settings.name,
    instructions: settings.instructions,
    model: settings.model,
    effort: settings.effort,
    keyEnc: settings.key ?? null,
    createdAt: now,
    updatedAt: now,
  })

  scoped.persist(agent)
  await scoped.flush()

  return agentView(agent)
}

export async function updateAgent({
  em,
  owner,
  id,
  settings,
}: {
  em: EntityManager
  owner: UserId
  id: AgentId
  settings: Settings
}): Promise<AgentView | null> {
  const scoped = em.fork()
  const agent = await scoped.findOne(Agent, { id, ownerId: owner })

  if (agent === null) {
    return null
  }

  agent.provider = settings.provider
  agent.name = settings.name
  agent.instructions = settings.instructions
  agent.model = settings.model
  agent.effort = settings.effort

  // An absent field keeps the stored key, so the form can leave the box blank.
  if (settings.key !== undefined) {
    agent.keyEnc = settings.key
  }

  await scoped.flush()

  return agentView(agent)
}

export async function removeAgent(em: EntityManager, owner: UserId, id: AgentId): Promise<boolean> {
  const scoped = em.fork()
  const agent = await scoped.findOne(Agent, { id, ownerId: owner })

  if (agent === null) {
    return false
  }

  scoped.remove(agent)
  await scoped.flush()

  return true
}
