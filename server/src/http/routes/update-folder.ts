import type { EntityManager } from '@mikro-orm/sql'
import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Folder } from '../../db/entities/Folder.ts'
import { folderOf } from '../find.ts'
import { freeName } from '../names.ts'
import { placed } from '../place.ts'
import { CONFLICT, NOT_FOUND, Refusal, body, pathId, required } from '../reply.ts'
import { inside, parentsOf } from '../tree.ts'
import { folderView } from '../views.ts'

// A body that names no parent leaves the folder where it sits.
async function movedFolder(
  scoped: EntityManager,
  fields: Record<string, unknown>,
  current: Folder | null,
): Promise<Folder | null> {
  if (!('parentId' in fields)) {
    return current
  }

  return fields.parentId === null ? null : folderOf(scoped, fields.parentId, 'parentId')
}

export function register(app: FastifyInstance, deps: Deps) {
  app.patch('/folders/:id', async (request) => {
    const folderId = pathId<'Folder'>((request.params as { id: string }).id, 'no_such_folder')
    const scoped = deps.em.fork()
    const folder = await scoped.findOne(Folder, { id: folderId })

    if (folder === null) {
      throw new Refusal(NOT_FOUND, 'no_such_folder')
    }

    const fields = body(request.body)

    if ('name' in fields) {
      const wanted = required(fields.name, 'name')

      folder.name = await freeName(scoped, folder.parent ?? null, wanted, folderId)
    }

    if ('parentId' in fields || 'position' in fields) {
      const parent = await movedFolder(scoped, fields, folder.parent ?? null)

      if (parent !== null && parent.id !== folder.parent?.id) {
        const parents = parentsOf(await scoped.find(Folder, {}))

        if (inside(parents, folderId, parent.id)) {
          throw new Refusal(CONFLICT, 'folder_cycle')
        }
      }

      folder.parent = parent
      folder.position = placed(fields, Number(folder.position))
    }

    await scoped.flush()

    return { folder: folderView(folder) }
  })
}
