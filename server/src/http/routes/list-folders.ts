import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Folder } from '../../db/entities/Folder.ts'
import { folderView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.get('/folders', async () => {
    const folders = await deps.em.fork().find(Folder, {}, { orderBy: { position: 'asc' } })

    return { folders: folders.map(folderView) }
  })
}
