import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Folder } from '../../db/entities/Folder.ts'
import { newId } from '../../db/ids.ts'
import { maybeFolder } from '../find.ts'
import { freeName } from '../names.ts'
import { nextPosition } from '../order.ts'
import { CREATED, body, required } from '../reply.ts'
import { folderView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/folders', async (request, reply) => {
    const fields = body(request.body)
    const wanted = required(fields.name, 'name')
    const scoped = deps.em.fork()
    const parent = await maybeFolder(scoped, fields.parentId, 'parentId')
    const folderName = await freeName(scoped, parent, wanted)
    const position = await nextPosition(scoped, parent)
    const folder = scoped.create(Folder, {
      id: newId<'Folder'>(),
      parent,
      name: folderName,
      position,
      ownerId: deps.owner,
      createdAt: new Date(),
    })

    scoped.persist(folder)
    await scoped.flush()

    return reply.code(CREATED).send({ folder: folderView(folder) })
  })
}
