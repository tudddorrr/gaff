import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { removeImage, validName } from '../../files.ts'
import { NO_CONTENT, NOT_FOUND, Refusal } from '../reply.ts'

export function register(app: FastifyInstance, _deps: Deps) {
  app.delete('/files/:name', async (request, reply) => {
    const name = (request.params as { name: string }).name

    if (!validName(name)) {
      throw new Refusal(NOT_FOUND, 'no_such_file')
    }

    const removed = await removeImage(name)

    if (!removed) {
      throw new Refusal(NOT_FOUND, 'no_such_file')
    }

    return reply.code(NO_CONTENT).send()
  })
}
