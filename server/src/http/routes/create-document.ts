import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'
import { newId } from '../../db/ids.ts'
import { maybeFolder } from '../find.ts'
import { nextPosition } from '../order.ts'
import { CREATED, body, required } from '../reply.ts'
import { documentView } from '../views.ts'

export const UNTITLED = 'Untitled'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/documents', async (request, reply) => {
    const fields = body(request.body)
    const scoped = deps.em.fork()
    const folder = await maybeFolder(scoped, fields.folderId, 'folderId')
    const title = 'title' in fields ? required(fields.title, 'title') : UNTITLED
    const position = await nextPosition(scoped, folder)
    const now = new Date()
    const document = scoped.create(Document, {
      id: newId<'Document'>(),
      title,
      position,
      folder,
      ownerId: deps.owner,
      createdAt: now,
      updatedAt: now,
    })

    scoped.persist(document)
    await scoped.flush()

    return reply.code(CREATED).send({ document: documentView(document) })
  })
}
