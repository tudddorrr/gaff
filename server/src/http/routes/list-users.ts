import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { User } from '../../db/entities/User.ts'

// A chat line names its writer, and the client holds no user rows of its own.
export function register(app: FastifyInstance, deps: Deps) {
  app.get('/users', async () => {
    const users = await deps.em.fork().find(User, {}, { orderBy: { createdAt: 'asc' } })

    return { users: users.map((user) => ({ id: user.id, displayName: user.displayName })) }
  })
}
