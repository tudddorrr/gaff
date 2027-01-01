import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'
import { Folder } from '../../db/entities/Folder.ts'
import { NOT_FOUND, NO_CONTENT, RefusalError, pathId } from '../reply.ts'
import { subtree } from '../tree.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.delete<{ Params: { id: string } }>('/folders/:id', async (request, reply) => {
    const folderId = pathId<'Folder'>(request.params.id, 'no_such_folder')
    const scoped = deps.em.fork()
    const all = await scoped.find(Folder, {})

    if (!all.some((folder) => folder.id === folderId)) {
      throw new RefusalError(NOT_FOUND, 'no_such_folder')
    }

    const gone = subtree(all, folderId)

    // The folder key only sets a document free, so its documents go first with their history.
    await scoped.nativeDelete(Document, { folder: { $in: gone } })
    await scoped.nativeDelete(Folder, { id: { $in: gone } })

    return reply.code(NO_CONTENT).send()
  })
}
