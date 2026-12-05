import type { IncomingMessage } from 'node:http'
import type { Duplex } from 'node:stream'
import Fastify from 'fastify'
import { createServer } from 'node:http'
import { HOST } from '../env.ts'

export type Upgrade = (request: IncomingMessage, socket: Duplex, head: Buffer) => void

export function startHttp(port: number, upgrade: Upgrade) {
  const app = Fastify({
    logger: true,
    serverFactory: (handler) => {
      const server = createServer(handler)

      server.on('upgrade', upgrade)

      return server
    },
  })

  app.get('/health', () => ({ ok: true }))

  return app.listen({ port, host: HOST }).then(() => app)
}
