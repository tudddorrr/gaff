import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { deviceKey } from '../../agent/profile.ts'

// Reads the device's model key back in clear text. The remote role holds no model keys,
// so it never registers this route.
export function register(app: FastifyInstance, deps: Deps) {
  app.get('/agent-profile/key', async () => ({ key: await deviceKey(deps.em, deps.owner) }))
}
