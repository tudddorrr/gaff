import type { UserId } from '../db/ids.ts'
import { asId } from '../db/ids.ts'

export const ACTOR_KIND = {
  user: 'user',
  agent: 'agent',
} as const

// What wrote the edit: a person typed it, or an agent run wrote it.
export type ActorKind = (typeof ACTOR_KIND)[keyof typeof ACTOR_KIND]

export type Actor = {
  actorId: UserId
  actorKind: ActorKind
}

const KINDS = new Set<string>(Object.values(ACTOR_KIND))

export function token(actorId: UserId, actorKind: ActorKind): string {
  return new URLSearchParams({ actor: actorId, kind: actorKind }).toString()
}

export function actorFrom(token: string): Actor | null {
  const params = new URLSearchParams(token)
  const actor = params.get('actor')
  const kind = params.get('kind')

  if (actor === null || kind === null || !KINDS.has(kind)) {
    return null
  }

  let actorId: UserId

  try {
    actorId = asId<'User'>(actor)
  } catch {
    return null
  }

  return { actorId, actorKind: kind as ActorKind }
}
