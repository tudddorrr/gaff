import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { Doc, applyUpdate, encodeStateAsUpdate, encodeStateVector } from 'yjs'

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

void test('a flush whose document is gone gives up instead of retrying forever', async () => {
  const document = await seedDocument(app.orm.em, { title: 'Short lived', ownerId: app.owner })
  const em = app.orm.em.fork()
  const log = new UpdateLog(app.orm.em)

  log.buffer({
    document,
    update: new Uint8Array([1]),
    actorId: app.owner,
    actorKind: 'user',
    runId: null,
  })

  // The delete lands inside the one second the log holds the edit for.
  await em.fork().nativeDelete(Document, { id: document })

  await log.flush(document)
  await log.flush(document)
  await log.flushAll()

  assert.equal(await em.fork().count(DocumentUpdate, { document }), 0)
})

void test('replay merges every row into one update', async () => {
  const document = await seedDocument(app.orm.em, { title: 'Long log', ownerId: app.owner })
  const em = app.orm.em.fork()
  const source = new Doc()

  source.getArray('chat').push(['one'])
  const before = encodeStateVector(source)
  const first = encodeStateAsUpdate(source)

  source.getArray('chat').push(['two'])
  const second = encodeStateAsUpdate(source, before)

  for (const [index, payload] of [first, second].entries()) {
    await em.fork().insert(DocumentUpdate, {
      document: em.getReference(Document, document),
      seq: index + 1,
      payload,
      actorId: app.owner,
      actorKind: 'user',
      runId: null,
      createdAt: new Date(),
    })
  }

  const log = new UpdateLog(app.orm.em)
  const update = await log.replay(document)

  assert.ok(update, 'replay answers one update, not a list of rows')

  const loaded = new Doc()

  applyUpdate(loaded, update)
  assert.deepEqual(loaded.getArray('chat').toArray(), ['one', 'two'])
})
