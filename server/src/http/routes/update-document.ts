import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'
import { idField, parse, position, text } from '../fields.ts'
import { movedFolder } from '../find.ts'
import { NOT_FOUND, RefusalError, pathId } from '../reply.ts'
import { documentView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.patch<{ Params: { id: string } }>('/documents/:id', async (request) => {
    const documentId = pathId<'Document'>(request.params.id, 'no_such_document')
    const scoped = deps.em.fork()
    const document = await scoped.findOne(Document, { id: documentId })

    if (document === null) {
      throw new RefusalError(NOT_FOUND, 'no_such_document')
    }

    const fields = parse(
      request.body,
      z.object({
        title: text.optional(),
        folderId: idField<'Folder'>().nullable().optional(),
        position: position.optional(),
      }),
    )

    if (fields.title !== undefined) {
      document.title = fields.title
    }

    if (fields.folderId !== undefined || fields.position !== undefined) {
      document.folder = await movedFolder({
        scoped,
        value: fields.folderId,
        current: document.folder ?? null,
      })
      document.position = fields.position ?? Number(document.position)
    }

    document.updatedAt = new Date()
    await scoped.flush()

    return { document: documentView(document) }
  })
}
