import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-log-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { DocumentUpdate } = await import('../src/db/entities/DocumentUpdate.ts')
const { UpdateLog } = await import('../src/sync/log.ts')
const { seedDocument } = await import('./support.ts')

const app = await start()

after(async () => {
  await app.stop()
})

test('a flush whose document is gone gives up instead of retrying forever', async () => {
  const document = await seedDocument(app.orm.em, { title: 'Short lived', ownerId: app.owner })
  const em = app.orm.em.fork()
  const log = new UpdateLog(app.orm.em)

  log.buffer(document, new Uint8Array([1]), app.owner, 'user', null)

  // The delete lands inside the one second the log holds the edit for.
  await em.fork().nativeDelete(Document, { id: document })

  await log.flush(document)
  await log.flush(document)
  await log.flushAll()

  assert.equal(await em.fork().count(DocumentUpdate, { document }), 0)
})
