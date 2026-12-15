import { HocuspocusProvider } from '@hocuspocus/provider'
import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import * as Y from 'yjs'
import type { DocumentId, UserId } from '../src/db/ids.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-starter-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { starterDocument, STARTER_TITLE } = await import('../src/db/starter-document.ts')
const { token } = await import('../src/sync/token.ts')
const { readBlocks, toMarkdown } = await import('../src/sync/blocks.ts')

const WAIT_MS = 5000
const PATIENCE_MS = 20

const app = await start()

after(async () => {
  await app.stop()
})

async function listed() {
  const response = await fetch(`${app.url}/documents`)

  return ((await response.json()) as { documents: { id: DocumentId; title: string }[] }).documents
}

async function text(document: DocumentId): Promise<string> {
  const doc = new Y.Doc()
  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: document,
    token: token(app.owner as UserId, 'user'),
    document: doc,
  })
  const deadline = Date.now() + WAIT_MS

  while (!provider.synced && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, PATIENCE_MS))
  }

  const seen = toMarkdown(readBlocks(doc))

  provider.destroy()
  doc.destroy()

  return seen
}

test('a device with no documents comes up with the tour', async () => {
  const documents = await listed()
  const [starter] = documents

  assert.equal(documents.length, 1)
  assert.ok(starter, 'the device came up with no document at all')
  assert.equal(starter.title, STARTER_TITLE)

  const body = await text(starter.id)

  assert.match(body, /^Gaff keeps your writing/)
  assert.doesNotMatch(body, /^# /)
  assert.match(body, /Where your writing lives/)
})

test('a second boot adds no second tour', async () => {
  await starterDocument(app.orm.em, app.owner as UserId)

  assert.equal(await listed().then((documents) => documents.length), 1)
  assert.equal(await app.orm.em.fork().count(Document, {}), 1)
})
