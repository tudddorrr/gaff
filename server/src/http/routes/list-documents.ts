import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'
import { documentView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.get('/documents', async () => {
    const documents = await deps.em.fork().find(Document, {}, { orderBy: { title: 'asc' } })

    return { documents: documents.map(documentView) }
  })
}
