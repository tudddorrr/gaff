import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'
import { NOT_FOUND, NO_CONTENT, RefusalError, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete<{ Params: { id: string } }>('/documents/:id', async (request, reply) => {
    const documentId = pathId<'Document'>(request.params.id, 'no_such_document')

    // Updates, comments and agent rows go with the row through their foreign keys.
    const removed = await deps.em.fork().nativeDelete(Document, { id: documentId })

    if (removed === 0) {
      throw new RefusalError(NOT_FOUND, 'no_such_document')
    }

    return reply.code(NO_CONTENT).send()
  })
}
