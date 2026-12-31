import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { IMAGE_TYPES, MAX_FILE_BYTES, extensionFor, saveImage, sniffImage } from '../../files.ts'
import { BAD_REQUEST, CREATED, PAYLOAD_TOO_LARGE, Refusal } from '../reply.ts'

export function register(app: FastifyInstance, _deps: Deps) {
  app.addContentTypeParser(IMAGE_TYPES, { parseAs: 'buffer' }, (_request, body, done) => {
    done(null, body)
  })

  app.post('/files', { bodyLimit: MAX_FILE_BYTES + 1 }, async (request, reply) => {
    const header = request.headers['content-type'] ?? ''
    const mime = (header.split(';')[0] ?? '').trim().toLowerCase()

    if (extensionFor(mime) === null) {
      throw new Refusal(BAD_REQUEST, 'file_not_image')
    }

    const body = request.body

    if (!Buffer.isBuffer(body) || body.length === 0) {
      throw new Refusal(BAD_REQUEST, 'file_not_image')
    }

    if (body.length > MAX_FILE_BYTES) {
      throw new Refusal(PAYLOAD_TOO_LARGE, 'file_too_large')
    }

    const detected = await sniffImage(body)

    if (detected === null) {
      throw new Refusal(BAD_REQUEST, 'file_not_image')
    }

    const url = await saveImage(body, detected)

    return reply.code(CREATED).send({ file: { url } })
  })
}
