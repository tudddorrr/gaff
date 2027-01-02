import type { FastifyInstance } from 'fastify'
import { z } from 'zod'
import type { Deps } from '../deps.ts'
import { Folder } from '../../db/entities/Folder.ts'
import { newId } from '../../db/ids.ts'
import { idField, parse, text } from '../fields.ts'
import { maybeFolder } from '../find.ts'
import { freeName } from '../names.ts'
import { nextPosition } from '../order.ts'
import { CREATED } from '../reply.ts'
import { folderView } from '../views.ts'

export function register(app: FastifyInstance, deps: Deps) {
  app.post('/folders', async (request, reply) => {
    const fields = parse(
      request.body,
      z.object({ name: text, parentId: idField<'Folder'>().nullable().optional() }),
    )
    const scoped = deps.em.fork()
    const parent = await maybeFolder(scoped, fields.parentId)
    const folderName = await freeName({ em: scoped, parent, wanted: fields.name })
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
