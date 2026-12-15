import { HocuspocusProvider } from '@hocuspocus/provider'
import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import * as Y from 'yjs'
import type { DocumentId, UserId } from '../src/db/ids.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-sync-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { DocumentUpdate } = await import('../src/db/entities/DocumentUpdate.ts')
const { newId } = await import('../src/db/ids.ts')
const { token } = await import('../src/sync/token.ts')
const { FLUSH_MS } = await import('../src/sync/log.ts')

type App = Awaited<ReturnType<typeof start>>
type Replica = {
  provider: HocuspocusProvider
  doc: Y.Doc
  markdown: () => string
  firstText: () => Y.Text
  close: () => void
}

const { BLOCKS, blockMap, readBlocks, toMarkdown } = await import('../src/sync/blocks.ts')
const WAIT_MS = 5000
const PATIENCE_MS = 20
const PAST_FLUSH_MS = FLUSH_MS + 500

let app: App = await start()

after(async () => {
  await app.stop()
})

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

async function waitFor(what: string, check: () => boolean | Promise<boolean>) {
  const deadline = Date.now() + WAIT_MS

  while (Date.now() < deadline) {
    if (await check()) {
      return
    }

    await sleep(PATIENCE_MS)
  }

  throw new Error(`timed out waiting for ${what}`)
}

async function seed() {
  const id = newId<'Document'>()
  const now = new Date()

  await app.orm.em.fork().insert(Document, {
    id,
    title: 'Sync spike',
    position: 1,
    ownerId: newId<'User'>(),
    createdAt: now,
    updatedAt: now,
  })

  return id
}

function replica(document: DocumentId, actor: string): Replica {
  const doc = new Y.Doc()
  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: document,
    token: token(actor as UserId, 'user'),
    document: doc,
  })

  const firstText = () => {
    const found = readBlocks(doc)[0]

    assert.ok(found, 'no block yet')

    const map = doc
      .getArray(BLOCKS)
      .toArray()
      .find((item) => item instanceof Y.Map && item.get('id') === found.id)

    assert.ok(map instanceof Y.Map, 'block is not a map')
    return map.get('text') as Y.Text
  }

  return {
    provider,
    doc,
    markdown: () => toMarkdown(readBlocks(doc)),
    firstText,
    close: () => {
      provider.destroy()
      doc.destroy()
    },
  }
}

async function synced(replica: Replica) {
  await waitFor('a synced replica', () => replica.provider.synced)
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

function replayed(rows: Row[]) {
  const doc = new Y.Doc()

  for (const row of rows) {
    Y.applyUpdate(doc, new Uint8Array(row.payload))
  }

  return toMarkdown(readBlocks(doc))
}

test('two replicas converge and the log survives a restart', async () => {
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

test('a migrated legacy document writes its blocks down so edits survive a restart', async () => {
  const document = await seed()
  const legacy = new Y.Doc()

  legacy.getText('content').insert(0, '# Old\n\nlegacy body')

  const payload = Y.encodeStateAsUpdate(legacy)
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
    .find((item) => item instanceof Y.Map && item.get('id') === body.id)
  assert.ok(map instanceof Y.Map, 'the text block is a map')
  const text = map.get('text') as Y.Text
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

test('a fast burst becomes one merged row', async () => {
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

test('a room that unloads and opens again keeps counting from the last row', async () => {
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

test('an unknown document, a malformed id, and a bad token are refused', async () => {
  const missing = newId<'Document'>()
  const refused = [
    replica(missing, newId<'User'>()),
    replica('not-a-uuid' as DocumentId, newId<'User'>()),
    replica(missing, 'not-a-user'),
  ]
  const reasons = await Promise.all(refused.map(failed))

  assert.deepEqual(reasons, ['unknown document', 'unknown document', 'invalid token'])

  for (const one of refused) {
    one.close()
  }
})
