import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { Folder } from '../../db/entities/Folder.ts'
import { idField, parse, position, text } from '../fields.ts'
import { movedFolder } from '../find.ts'
import { freeName } from '../names.ts'
import { CONFLICT, NOT_FOUND, RefusalError, pathId } from '../reply.ts'
import { inside, parentsOf } from '../tree.ts'
import { folderView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.patch<{ Params: { id: string } }>('/folders/:id', async (request) => {
    const folderId = pathId<'Folder'>(request.params.id, 'no_such_folder')
    const scoped = deps.em.fork()
    const folder = await scoped.findOne(Folder, { id: folderId })

    if (folder === null) {
      throw new RefusalError(NOT_FOUND, 'no_such_folder')
    }

    const fields = parse(
      request.body,
      z.object({
        name: text.optional(),
        parentId: idField<'Folder'>().nullable().optional(),
        position: position.optional(),
      }),
    )

    if (fields.name !== undefined) {
      folder.name = await freeName({
        em: scoped,
        parent: folder.parent ?? null,
        wanted: fields.name,
        itself: folderId,
      })
    }

    if (fields.parentId !== undefined || fields.position !== undefined) {
      const parent = await movedFolder({
        scoped,
        value: fields.parentId,
        current: folder.parent ?? null,
      })

      if (parent !== null && parent.id !== folder.parent?.id) {
        const parents = parentsOf(await scoped.find(Folder, {}))

        if (inside(parents, folderId, parent.id)) {
          throw new RefusalError(CONFLICT, 'folder_cycle')
        }
      }

      folder.parent = parent
      folder.position = fields.position ?? Number(folder.position)
    }

    await scoped.flush()

    return { folder: folderView(folder) }
  })
}
