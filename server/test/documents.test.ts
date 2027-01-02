import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { z } from 'zod'
import type { DocumentId, FolderId } from '../src/db/ids.ts'
import { asId } from '../src/db/ids.ts'
import { client } from './support.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-docs-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { readFile } = await import('node:fs/promises')
const { Comment } = await import('../src/db/entities/Comment.ts')
const { Document } = await import('../src/db/entities/Document.ts')
const { DocumentUpdate } = await import('../src/db/entities/DocumentUpdate.ts')
const { newId } = await import('../src/db/ids.ts')

const app = await start()

after(async () => {
  await app.stop()
})

const call = client(app)

const FolderSchema = z.object({
  id: z.string(),
  name: z.string(),
  parentId: z.string().nullable(),
  position: z.number(),
})

const DocumentSchema = z.object({
  id: z.string(),
  title: z.string(),
  folderId: z.string().nullable(),
  position: z.number(),
})

const Folders = z.array(FolderSchema)
const Documents = z.array(DocumentSchema)

async function newFolder(name: string, parentId?: string): Promise<FolderId> {
  const { status, body } = await call('POST', '/folders', { name, parentId })

  assert.equal(status, 201, JSON.stringify(body))

  return asId<'Folder'>(FolderSchema.parse(body.folder).id)
}

async function newDocument(title: string, folderId?: string): Promise<DocumentId> {
  const { status, body } = await call('POST', '/documents', { title, folderId })

  assert.equal(status, 201, JSON.stringify(body))

  return asId<'Document'>(DocumentSchema.parse(body.document).id)
}

void test('the server publishes a local user next to the url', async () => {
  const published = await readFile(join(process.env.GAFF_DATA_DIR ?? '', 'server.url'), 'utf8')

  assert.match(published, /^http http:\/\/127\.0\.0\.1:\d+$/m)
  assert.match(published, /^user [0-9a-f-]{36}$/m)
})

void test('a folder nests, renames, and refuses to move inside itself', async () => {
  const outer = await newFolder('outer')
  const inner = await newFolder('inner', outer)
  const folders = await call('GET', '/folders')

  assert.equal(folders.status, 200)

  // Siblings never share a position, and a folder inside another is at its own level's first
  // place, so the list order between the two levels says nothing.
  const parents = new Map(
    Folders.parse(folders.body.folders).map((one): [string, string | null] => [
      one.id,
      one.parentId,
    ]),
  )

  assert.equal(parents.size, 2)
  assert.equal(parents.get(outer), null)
  assert.equal(parents.get(inner), outer)

  const renamed = await call('PATCH', `/folders/${outer}`, { name: 'renamed' })

  assert.equal(renamed.status, 200)
  assert.equal(FolderSchema.parse(renamed.body.folder).name, 'renamed')

  const cycle = await call('PATCH', `/folders/${outer}`, { parentId: inner })

  assert.equal(cycle.status, 409)

  const unnamed = await call('POST', '/folders', { name: '  ' })

  assert.equal(unnamed.status, 400)
})

void test('two folders of one level never share a name', async () => {
  const first = await newFolder('Report')
  const second = await newFolder('Report')

  assert.equal(first === second, false)

  const folders = await call('GET', '/folders')
  const names = Folders.parse(folders.body.folders)
    .filter((folder) => folder.id === first || folder.id === second)
    .map((folder) => folder.name)
    .sort()

  assert.deepEqual(names, ['Report', 'Report 2'])

  // Renaming onto a taken name keeps the row distinct.
  const other = await newFolder('Other')
  const renamed = await call('PATCH', `/folders/${other}`, { name: 'Report' })

  assert.equal(renamed.status, 200)
  assert.equal(FolderSchema.parse(renamed.body.folder).name, 'Report 3')

  // A folder that already holds the name keeps it.
  const again = await call('PATCH', `/folders/${second}`, { name: 'Report' })

  assert.equal(FolderSchema.parse(again.body.folder).name, 'Report 2')

  // Another level may use the same name.
  const nested = await newFolder('Report', first)
  const foldersAfter = await call('GET', '/folders')
  const child = Folders.parse(foldersAfter.body.folders).find((folder) => folder.id === nested)

  assert.equal(child?.name, 'Report')
  assert.equal(child?.parentId, first)
})

void test('a document lands in a folder, moves, and renames', async () => {
  const first = await newFolder('one')
  const second = await newFolder('two')
  const document = await newDocument('Budget', first)
  const listed = await call('GET', '/documents')
  const found = Documents.parse(listed.body.documents).find((one) => one.id === document)

  assert.deepEqual(found, { id: document, title: 'Budget', folderId: first, position: 1 })

  const moved = await call('PATCH', `/documents/${document}`, { folderId: second, title: 'Plan' })

  assert.equal(moved.status, 200)
  assert.deepEqual(moved.body.document, {
    id: document,
    title: 'Plan',
    folderId: second,
    position: 1,
  })

  const root = await call('PATCH', `/documents/${document}`, { folderId: null })

  assert.equal(DocumentSchema.parse(root.body.document).folderId, null)

  const missing = await call('POST', '/documents', { folderId: newId<'Folder'>() })

  assert.equal(missing.status, 404)
})

void test('documents list in position order', async () => {
  const folder = await newFolder('order')
  const zeta = await newDocument('Zeta', folder)
  const alpha = await newDocument('Alpha', folder)
  const listed = await call('GET', '/documents')
  const ids = Documents.parse(listed.body.documents)
    .filter((one) => one.folderId === folder)
    .map((one) => one.id)

  assert.deepEqual(ids, [zeta, alpha])
})

void test('deleting a document takes its updates and comments', async () => {
  const document = await newDocument('Short lived')
  const em = app.orm.em.fork()

  await em.insert(DocumentUpdate, {
    document: em.getReference(Document, document),
    seq: 1,
    payload: new Uint8Array([0]),
    actorId: app.owner,
    actorKind: 'user',
    runId: null,
    createdAt: new Date(),
  })
  await em.insert(Comment, {
    id: newId<'Comment'>(),
    document: em.getReference(Document, document),
    authorId: app.owner,
    anchor: new Uint8Array([0]),
    body: 'a note',
    resolvedAt: null,
    createdAt: new Date(),
  })

  const gone = await call('DELETE', `/documents/${document}`)

  assert.equal(gone.status, 204)
  assert.equal(await em.fork().count(DocumentUpdate, { document }), 0)
  assert.equal(await em.fork().count(Comment, { document }), 0)
  assert.equal((await call('DELETE', `/documents/${document}`)).status, 404)
})

void test('deleting a folder takes its folders and documents', async () => {
  const outer = await newFolder('whole')
  const inner = await newFolder('part', outer)
  await newDocument('Inside', inner)
  await newDocument('Beside', outer)
  await newDocument('Elsewhere')

  const nested = await call('DELETE', `/folders/${outer}`)

  assert.equal(nested.status, 204)

  const left = await call('GET', '/documents')
  const titles = Documents.parse(left.body.documents).map((one) => one.title)

  assert.deepEqual(
    titles.filter((title) => title === 'Inside' || title === 'Beside'),
    [],
  )
  assert.ok(titles.includes('Elsewhere'))

  const folders = await call('GET', '/folders')
  const ids = new Set(Folders.parse(folders.body.folders).map((one) => one.id))

  assert.ok(!ids.has(outer) && !ids.has(inner))
  assert.equal((await call('DELETE', `/folders/${outer}`)).status, 404)
})
