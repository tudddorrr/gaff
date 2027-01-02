import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { readImage } from '../../files.ts'
import { NOT_FOUND, RefusalError } from '../reply.ts'

export function register(app: FastifyInstance, _deps: Deps) {
  app.get<{ Params: { name: string } }>('/files/:name', async (request, reply) => {
    const name = request.params.name
    const file = await readImage(name)

    if (file === null) {
      throw new RefusalError(NOT_FOUND, 'no_such_file')
    }

    return reply
      .header('content-type', file.mime)
      .header('cache-control', 'public, max-age=31536000, immutable')
      .send(file.bytes)
  })
}
