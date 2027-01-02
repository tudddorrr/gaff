import type { IncomingMessage } from 'node:http'
import type { Duplex } from 'node:stream'
import Fastify from 'fastify'
import { createServer } from 'node:http'
import type { Deps } from './deps.ts'
import { HOST } from '../env.ts'
import { INTERNAL, PAYLOAD_TOO_LARGE, RefusalError } from './reply.ts'
import { register as authorizeConnector } from './routes/authorize-connector.ts'
import { register as checkAgent } from './routes/check-agent.ts'
import { register as checkConnector } from './routes/check-connector.ts'
import { register as createAgent } from './routes/create-agent.ts'
import { register as createConnector } from './routes/create-connector.ts'
import { register as createDocument } from './routes/create-document.ts'
import { register as createFile } from './routes/create-file.ts'
import { register as createFolder } from './routes/create-folder.ts'
import { register as deleteAgent } from './routes/delete-agent.ts'
import { register as deleteConnector } from './routes/delete-connector.ts'
import { register as deleteDocument } from './routes/delete-document.ts'
import { register as deleteFile } from './routes/delete-file.ts'
import { register as deleteFolder } from './routes/delete-folder.ts'
import { register as getAgentKey } from './routes/get-agent-key.ts'
import { register as getAgentModels } from './routes/get-agent-models.ts'
import { register as getFile } from './routes/get-file.ts'
import { register as listAgents } from './routes/list-agents.ts'
import { register as listConnectors } from './routes/list-connectors.ts'
import { register as listDocuments } from './routes/list-documents.ts'
import { register as listFolders } from './routes/list-folders.ts'
import { register as listUsers } from './routes/list-users.ts'
import { register as oauthCallback } from './routes/oauth-callback.ts'
import { register as searchDocuments } from './routes/search-documents.ts'
import { register as sendMessage } from './routes/send-message.ts'
import { register as updateAgent } from './routes/update-agent.ts'
import { register as updateConnector } from './routes/update-connector.ts'
import { register as updateDocument } from './routes/update-document.ts'
import { register as updateFolder } from './routes/update-folder.ts'

export type Upgrade = (request: IncomingMessage, socket: Duplex, head: Buffer) => void

const ROUTES = [
  listFolders,
  createFolder,
  updateFolder,
  deleteFolder,
  listDocuments,
  searchDocuments,
  createDocument,
  updateDocument,
  deleteDocument,
  createFile,
  getFile,
  deleteFile,
  sendMessage,
  listAgents,
  createAgent,
  updateAgent,
  deleteAgent,
  getAgentKey,
  getAgentModels,
  checkAgent,
  listUsers,
  listConnectors,
  createConnector,
  updateConnector,
  checkConnector,
  authorizeConnector,
  oauthCallback,
  deleteConnector,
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
    if (error instanceof RefusalError) {
      return reply.code(error.status).send({
        error: { code: error.code, params: error.params },
      })
    }

    const status = (error as Error & { statusCode?: number }).statusCode
    const files = request.url === '/files' || request.url.startsWith('/files/')

    if (files && status === 413) {
      return reply.code(PAYLOAD_TOO_LARGE).send({ error: { code: 'file_too_large', params: {} } })
    }

    if (files && status === 415) {
      return reply.code(400).send({ error: { code: 'file_not_image', params: {} } })
    }

    request.log.error(error)
    reply.code(INTERNAL).send({ error: { code: 'internal', params: {} } })
  })

  for (const route of ROUTES) {
    route(app, deps)
  }

  return app.listen({ port, host: HOST }).then(() => app)
}
