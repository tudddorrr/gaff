import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import type { UserId } from '../src/db/ids.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-log-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { DocumentUpdate } = await import('../src/db/entities/DocumentUpdate.ts')
const { newId } = await import('../src/db/ids.ts')
const { UpdateLog } = await import('../src/sync/log.ts')

const app = await start()

after(async () => {
  await app.stop()
})

test('a flush whose document is gone gives up instead of retrying forever', async () => {
  const document = newId<'Document'>()
  const now = new Date()
  const em = app.orm.em.fork()

  await em.insert(Document, {
    id: document,
    title: 'Short lived',
    position: 1,
    ownerId: app.owner,
    createdAt: now,
    updatedAt: now,
  })

  const log = new UpdateLog(app.orm.em)

  log.buffer(document, new Uint8Array([1]), app.owner as UserId, 'user', null)

  // The delete lands inside the one second the log holds the edit for.
  await em.fork().nativeDelete(Document, { id: document })

  await log.flush(document)
  await log.flush(document)
  await log.flushAll()

  assert.equal(await em.fork().count(DocumentUpdate, { document }), 0)
})
