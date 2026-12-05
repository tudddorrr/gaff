import Fastify from 'fastify'
import { HOST } from '../env.ts'

export function startHttp(port: number) {
  const app = Fastify({ logger: true })

  app.get('/health', () => ({ ok: true }))

  return app.listen({ port, host: HOST }).then(() => app)
}
