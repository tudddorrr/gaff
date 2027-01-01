import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { z } from 'zod'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-files-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { MAX_FILE_BYTES } = await import('../src/files.ts')

const app = await start()

after(async () => {
  await app.stop()
})

const Upload = z.object({ file: z.object({ url: z.string() }) })
const Failure = z.object({ error: z.object({ code: z.string() }) })

const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==',
  'base64',
)

void test('an uploaded image serves back at its address and can be removed', async () => {
  const upload = await fetch(`${app.url}/files`, {
    method: 'POST',
    headers: { 'content-type': 'image/png' },
    body: PNG,
  })
  const answer = Upload.parse(await upload.json())

  assert.equal(upload.status, 201)
  assert.match(answer.file.url, /^\/files\/[0-9a-f-]{36}\.png$/)

  const served = await fetch(`${app.url}${answer.file.url}`)

  assert.equal(served.status, 200)
  assert.equal(served.headers.get('content-type'), 'image/png')
  assert.deepEqual(Buffer.from(await served.arrayBuffer()), PNG)

  const removed = await fetch(`${app.url}${answer.file.url}`, { method: 'DELETE' })

  assert.equal(removed.status, 204)

  const gone = await fetch(`${app.url}${answer.file.url}`)

  assert.equal(gone.status, 404)
  assert.equal(Failure.parse(await gone.json()).error.code, 'no_such_file')
})

void test('a file that is not an image is refused', async () => {
  const upload = await fetch(`${app.url}/files`, {
    method: 'POST',
    headers: { 'content-type': 'text/plain' },
    body: 'not a photo',
  })

  assert.equal(upload.status, 400)
  assert.equal(Failure.parse(await upload.json()).error.code, 'file_not_image')
})

void test('a photo over the cap is refused', async () => {
  const upload = await fetch(`${app.url}/files`, {
    method: 'POST',
    headers: { 'content-type': 'image/jpeg' },
    body: Buffer.alloc(MAX_FILE_BYTES + 1),
  })

  assert.equal(upload.status, 413)
  assert.equal(Failure.parse(await upload.json()).error.code, 'file_too_large')
})

void test('bytes that only claim to be a PNG are refused', async () => {
  const upload = await fetch(`${app.url}/files`, {
    method: 'POST',
    headers: { 'content-type': 'image/png' },
    body: 'not a photo',
  })

  assert.equal(upload.status, 400)
  assert.equal(Failure.parse(await upload.json()).error.code, 'file_not_image')
})

void test('removing a missing file answers no such file', async () => {
  const removed = await fetch(`${app.url}/files/00000000-0000-0000-0000-000000000000.png`, {
    method: 'DELETE',
  })

  assert.equal(removed.status, 404)
  assert.equal(Failure.parse(await removed.json()).error.code, 'no_such_file')
})
