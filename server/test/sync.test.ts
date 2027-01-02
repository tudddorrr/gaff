import type { Text as YText } from 'yjs'
import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { Doc, applyUpdate, encodeStateAsUpdate } from 'yjs'
import type { DocumentId } from '../src/db/ids.ts'
import { replica as openRoom, seedDocument, sleep, synced, waitFor } from './support.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-sync-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { DocumentUpdate } = await import('../src/db/entities/DocumentUpdate.ts')
const { newId } = await import('../src/db/ids.ts')
const { FLUSH_MS } = await import('../src/sync/log.ts')
const { BLOCKS, blockMap, isMap, isText, readBlocks, toMarkdown } =
  await import('../src/sync/blocks.ts')

type App = Awaited<ReturnType<typeof start>>
type Replica = ReturnType<typeof openRoom> & { firstText: () => YText }
const PAST_FLUSH_MS = FLUSH_MS + 500

let app: App = await start()

after(async () => {
  await app.stop()
})

async function seed() {
  return seedDocument(app.orm.em)
}

function replica(document: string, actor: string): Replica {
  const room = openRoom(app, document, actor)

  const firstText = () => {
    const found = readBlocks(room.doc)[0]

    assert.ok(found, 'no block yet')

    const map = room.doc
      .getArray(BLOCKS)
      .toArray()
      .find((item) => isMap(item) && item.get('id') === found.id)

    if (map === undefined || !isMap(map)) {
      throw new Error('block is not a map')
    }

    const text = map.get('text')

    if (!isText(text)) {
      throw new Error('block text is not text')
    }

    return text
  }

  return { ...room, firstText }
}

function failed(replica: Replica): Promise<string> {
  return new Promise((resolve) => {
    replica.provider.on('authenticationFailed', ({ reason }: { reason: string }) => resolve(reason))
  })
}

async function rowsOf(document: DocumentId) {
  return app.orm.em.fork().find(DocumentUpdate, { document }, { orderBy: { seq: 'asc' } })
}

type Row = Awaited<ReturnType<typeof rowsOf>>[number]

function replayed(rows: Array<Row>) {
  const doc = new Doc()

  for (const row of rows) {
    applyUpdate(doc, new Uint8Array(row.payload))
  }

  return toMarkdown(readBlocks(doc))
}

void test('two replicas converge and the log survives a restart', async () => {
  const document = await seed()
  const alex = newId<'User'>()
  const sam = newId<'User'>()
  const one = replica(document, alex)
  const two = replica(document, sam)

  await synced(one)
  await synced(two)

  one.doc.transact(() => {
    one.doc.getArray(BLOCKS).push([blockMap({ id: 'b1', kind: 'text', text: 'hello ' })])
  })
  await waitFor('the first edit on the second replica', () => two.markdown() === 'hello ')
  await sleep(PAST_FLUSH_MS)

  two.firstText().insert(two.firstText().length, 'world')
  await waitFor('the second edit on the first replica', () => one.markdown() === 'hello world')
  await sleep(PAST_FLUSH_MS)

  const rows = await rowsOf(document)

  assert.deepEqual(
    rows.map((row) => row.seq),
    rows.map((_, index) => index + 1),
  )
  assert.deepEqual(
    rows.map((row) => row.actorId),
    [alex, sam],
  )
  assert.ok(rows.every((row) => row.actorKind === 'user'))
  assert.ok(rows.every((row) => row.runId === null))
  assert.equal(replayed(rows), 'hello world')

  one.close()
  two.close()
  await app.stop()

  app = await start()

  const reader = replica(document, newId<'User'>())

  await synced(reader)
  await waitFor('the text after a restart', () => reader.markdown() === 'hello world')

  reader.close()
})

void test('a migrated legacy document writes its blocks down so edits survive a restart', async () => {
  const document = await seed()
  const legacy = new Doc()

  legacy.getText('content').insert(0, '# Old\n\nlegacy body')

  const payload = encodeStateAsUpdate(legacy)
  const em = app.orm.em.fork()

  legacy.destroy()
  await em.insert(DocumentUpdate, {
    document: em.getReference(Document, document),
    seq: 1,
    payload,
    actorId: newId<'User'>(),
    actorKind: 'user',
    runId: null,
    createdAt: new Date(),
  })

  const one = replica(document, newId<'User'>())
  await synced(one)
  await waitFor('the migrated blocks', () => one.markdown() === '# Old\n\nlegacy body')

  const body = readBlocks(one.doc).find((block) => block.kind === 'text')
  assert.ok(body, 'the legacy text became a text block')

  const map = one.doc
    .getArray(BLOCKS)
    .toArray()
    .find((item) => isMap(item) && item.get('id') === body.id)

  if (map === undefined || !isMap(map)) {
    throw new Error('the text block is a map')
  }

  const text = map.get('text')

  if (!isText(text)) {
    throw new Error('the text block is not text')
  }

  text.insert(text.length, ' edited')
  await waitFor(
    'the edit on the first replica',
    () => one.markdown() === '# Old\n\nlegacy body edited',
  )
  await sleep(PAST_FLUSH_MS)

  one.close()
  await sleep(PAST_FLUSH_MS)
  await app.stop()
  app = await start()

  const reader = replica(document, newId<'User'>())
  await synced(reader)
  await waitFor(
    'the migrated edit after a restart',
    () => reader.markdown() === '# Old\n\nlegacy body edited',
  )
  assert.equal(reader.doc.getText('content').length, 0, 'the legacy text stayed in the room')

  reader.close()
})

void test('a fast burst becomes one merged row', async () => {
  const document = await seed()
  const one = replica(document, newId<'User'>())

  await synced(one)

  one.doc.transact(() => {
    one.doc.getArray(BLOCKS).push([blockMap({ id: 'b1', kind: 'text', text: '' })])
  })
  await waitFor('the empty block', () => one.markdown() === '')

  for (const letter of ['a', 'b', 'c', 'd', 'e']) {
    one.firstText().insert(one.firstText().length, letter)
  }

  await sleep(PAST_FLUSH_MS)

  const rows = await rowsOf(document)

  assert.equal(rows.length, 1)
  assert.equal(replayed(rows), 'abcde')

  one.close()
})

void test('a room that unloads and opens again keeps counting from the last row', async () => {
  const document = await seed()
  const one = replica(document, newId<'User'>())

  await synced(one)
  one.doc.transact(() => {
    one.doc.getArray(BLOCKS).push([blockMap({ id: 'b1', kind: 'text', text: 'one' })])
  })
  await sleep(PAST_FLUSH_MS)
  one.close()
  await sleep(PAST_FLUSH_MS)

  const again = replica(document, newId<'User'>())

  await synced(again)
  again.firstText().insert(again.firstText().length, ' two')
  await sleep(PAST_FLUSH_MS)

  const rows = await rowsOf(document)

  assert.deepEqual(
    rows.map((row) => row.seq),
    [1, 2],
  )
  assert.equal(replayed(rows), 'one two')

  again.close()
})

void test('an unknown document, a malformed id, and a bad token are refused', async () => {
  const missing = newId<'Document'>()
  const refused = [
    replica(missing, newId<'User'>()),
    replica('not-a-uuid', newId<'User'>()),
    replica(missing, 'not-a-user'),
  ]
  const reasons = await Promise.all(refused.map(failed))

  assert.deepEqual(reasons, ['unknown document', 'unknown document', 'invalid token'])

  for (const one of refused) {
    one.close()
  }
})
