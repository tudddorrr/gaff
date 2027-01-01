import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { z } from 'zod'
import type { DocumentId } from '../src/db/ids.ts'
import { asId } from '../src/db/ids.ts'
import { client, roomText } from './support.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-starter-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { starterDocument, STARTER_TITLE } = await import('../src/db/starter-document.ts')

const app = await start()
const call = client(app)

after(async () => {
  await app.stop()
})

const Documents = z.array(z.object({ id: z.string(), title: z.string() }))

async function listed(): Promise<Array<{ id: DocumentId; title: string }>> {
  const { body } = await call('GET', '/documents')

  return Documents.parse(body.documents).map((one) => ({
    id: asId<'Document'>(one.id),
    title: one.title,
  }))
}

void test('a device with no documents comes up with the tour', async () => {
  const documents = await listed()
  const [starter] = documents

  assert.equal(documents.length, 1)
  assert.ok(starter, 'the device came up with no document at all')
  assert.equal(starter.title, STARTER_TITLE)

  const body = await roomText(app, starter.id, app.owner)

  assert.match(body, /^Gaff keeps your writing/)
  assert.doesNotMatch(body, /^# /)
  assert.match(body, /Where your writing lives/)
})

void test('a second boot adds no second tour', async () => {
  await starterDocument(app.orm.em, app.owner)

  assert.equal(await listed().then((documents) => documents.length), 1)
  assert.equal(await app.orm.em.fork().count(Document, {}), 1)
})
