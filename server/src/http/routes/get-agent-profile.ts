import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { readProfile } from '../../agent/profile.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.get('/agent-profile', async () => ({ profile: await readProfile(deps.em, deps.owner) }))
}
