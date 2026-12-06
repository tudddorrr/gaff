import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'
import { folderOf } from '../find.ts'
import { placed } from '../place.ts'
import { NOT_FOUND, Refusal, body, pathId, required } from '../reply.ts'
import { documentView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.patch('/documents/:id', async (request) => {
    const documentId = pathId<'Document'>((request.params as { id: string }).id, 'no_such_document')
    const scoped = deps.em.fork()
    const document = await scoped.findOne(Document, { id: documentId })

    if (document === null) {
      throw new Refusal(NOT_FOUND, 'no_such_document')
    }

    const fields = body(request.body)

    if ('title' in fields) {
      document.title = required(fields.title, 'title')
    }

    if ('folderId' in fields || 'position' in fields) {
      document.folder =
        'folderId' in fields
          ? fields.folderId === null
            ? null
            : await folderOf(scoped, fields.folderId, 'folderId')
          : document.folder
      document.position = placed(fields, Number(document.position))
    }

    document.updatedAt = new Date()
    await scoped.flush()

    return { document: documentView(document) }
  })
}
