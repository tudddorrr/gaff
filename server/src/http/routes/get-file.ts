import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { readImage } from '../../files.ts'
import { NOT_FOUND, Refusal } from '../reply.ts'

export function register(app: FastifyInstance, _deps: Deps) {
  app.get('/files/:name', async (request, reply) => {
    const name = (request.params as { name: string }).name
    const file = await readImage(name)

    if (file === null) {
      throw new Refusal(NOT_FOUND, 'no_such_file')
    }

    return reply
      .header('content-type', file.mime)
      .header('cache-control', 'public, max-age=31536000, immutable')
      .send(file.bytes)
  })
}
