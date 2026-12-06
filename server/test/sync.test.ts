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
  text: Y.Text
  close: () => void
}

const TEXT = 'content'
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

  return {
    provider,
    text: doc.getText(TEXT),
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

  return doc.getText(TEXT).toJSON()
}

test('two replicas converge and the log survives a restart', async () => {
  const document = await seed()
  const alex = newId<'User'>()
  const sam = newId<'User'>()
  const one = replica(document, alex)
  const two = replica(document, sam)

  await synced(one)
  await synced(two)

  one.text.insert(0, 'hello ')
  await waitFor('the first edit on the second replica', () => two.text.toJSON() === 'hello ')
  await sleep(PAST_FLUSH_MS)

  two.text.insert(two.text.length, 'world')
  await waitFor('the second edit on the first replica', () => one.text.toJSON() === 'hello world')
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
  await waitFor('the text after a restart', () => reader.text.toJSON() === 'hello world')

  reader.close()
})

test('a fast burst becomes one merged row', async () => {
  const document = await seed()
  const one = replica(document, newId<'User'>())

  await synced(one)

  for (const letter of ['a', 'b', 'c', 'd', 'e']) {
    one.text.insert(one.text.length, letter)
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
  one.text.insert(0, 'one')
  await sleep(PAST_FLUSH_MS)
  one.close()
  await sleep(PAST_FLUSH_MS)

  const again = replica(document, newId<'User'>())

  await synced(again)
  again.text.insert(again.text.length, ' two')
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
