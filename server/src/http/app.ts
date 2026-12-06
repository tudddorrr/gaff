import type { IncomingMessage } from 'node:http'
import type { Duplex } from 'node:stream'
import Fastify from 'fastify'
import { createServer } from 'node:http'
import type { Deps } from './deps.ts'
import { HOST } from '../env.ts'
import { sentence } from './refusals.ts'
import { INTERNAL, Refusal } from './reply.ts'
import * as createDocument from './routes/create-document.ts'
import * as createFolder from './routes/create-folder.ts'
import * as deleteDocument from './routes/delete-document.ts'
import * as deleteFolder from './routes/delete-folder.ts'
import * as listDocuments from './routes/list-documents.ts'
import * as listFolders from './routes/list-folders.ts'
import * as updateDocument from './routes/update-document.ts'
import * as updateFolder from './routes/update-folder.ts'

export type Upgrade = (request: IncomingMessage, socket: Duplex, head: Buffer) => void

const ROUTES = [
  listFolders,
  createFolder,
  updateFolder,
  deleteFolder,
  listDocuments,
  createDocument,
  updateDocument,
  deleteDocument,
]

export function startHttp(port: number, upgrade: Upgrade, deps: Deps) {
  const app = Fastify({
    logger: true,
    serverFactory: (handler) => {
      const server = createServer(handler)

      server.on('upgrade', upgrade)

      return server
    },
  })

  app.get('/health', () => ({ ok: true }))

  app.setErrorHandler((error: Error, request, reply) => {
    if (error instanceof Refusal) {
      return reply.code(error.status).send({
        error: { code: error.code, params: error.params },
        message: sentence(error.code, error.params),
      })
    }

    request.log.error(error)
    reply
      .code(INTERNAL)
      .send({ error: { code: 'internal', params: {} }, message: sentence('internal', {}) })
  })

  for (const route of ROUTES) {
    route.register(app, deps)
  }

  return app.listen({ port, host: HOST }).then(() => app)
}
