import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { ask } from '../../agent/run.ts'
import { Document } from '../../db/entities/Document.ts'
import { parse, text } from '../fields.ts'
import { ACCEPTED, CONFLICT, NOT_FOUND, RefusalError, pathId } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post<{ Params: { id: string } }>('/documents/:id/messages', async (request, reply) => {
    const documentId = pathId<'Document'>(request.params.id, 'no_such_document')
    const message = parse(request.body, z.object({ text })).text
    const found = await deps.em.fork().count(Document, { id: documentId })

    if (found === 0) {
      throw new RefusalError(NOT_FOUND, 'no_such_document')
    }

    const outcome = await ask(deps.rooms, deps.em, {
      document: documentId,
      author: deps.owner,
      text: message,
    })

    if ('refused' in outcome) {
      throw new RefusalError(CONFLICT, outcome.refused)
    }

    // The run answers later, so the message is what this request has to show for itself.
    return reply.code(ACCEPTED).send({ message: outcome.message })
  })
}
