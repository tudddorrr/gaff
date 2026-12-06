import type { EntityManager } from '@mikro-orm/sql'
import { userInfo } from 'node:os'
import type { UserId } from './ids.ts'
import { User } from './entities/User.ts'
import { newId } from './ids.ts'

const FALLBACK_NAME = 'you'

function name(): string {
  try {
    return userInfo().username || FALLBACK_NAME
  } catch {
    return FALLBACK_NAME
  }
}

// The device has one user until step 4 puts a session in its place.
export async function localUser(em: EntityManager): Promise<UserId> {
  const scoped = em.fork()
  const [found] = await scoped.find(User, {}, { orderBy: { createdAt: 'asc' }, limit: 1 })

  if (found !== undefined) {
    return found.id
  }

  const id = newId<'User'>()

  scoped.persist(
    scoped.create(User, {
      id,
      username: null,
      displayName: name(),
      pwHash: null,
      provider: null,
      subject: null,
      createdAt: new Date(),
    }),
  )
  await scoped.flush()

  return id
}
