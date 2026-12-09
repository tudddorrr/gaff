import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { ask } from '../../agent/run.ts'
import { Document } from '../../db/entities/Document.ts'
import { ACCEPTED, CONFLICT, NOT_FOUND, Refusal, body, pathId, required } from '../reply.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/documents/:id/messages', async (request, reply) => {
    const documentId = pathId<'Document'>((request.params as { id: string }).id, 'no_such_document')
    const text = required(body(request.body).text, 'text')
    const found = await deps.em.fork().count(Document, { id: documentId })

    if (found === 0) {
      throw new Refusal(NOT_FOUND, 'no_such_document')
    }

    const outcome = await ask(deps.rooms, deps.em, {
      document: documentId,
      author: deps.owner,
      text,
    })

    if ('refused' in outcome) {
      throw new Refusal(CONFLICT, outcome.refused)
    }

    // The run answers later, so the message is what this request has to show for itself.
    return reply.code(ACCEPTED).send({ message: outcome.message })
  })
}
