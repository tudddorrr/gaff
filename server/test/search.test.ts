import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { z } from 'zod'
import type { DocumentId } from '../src/db/ids.ts'
import type { JsonObject } from '../src/json.ts'
import { asId } from '../src/db/ids.ts'
import { client, replica, synced, waitFor } from './support.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-search-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { parseMarkdown, writeBlocks } = await import('../src/sync/blocks.ts')

const app = await start()

after(async () => {
  await app.stop()
})

const call = client(app)

const DocumentSchema = z.object({ id: z.string() })

const MatchSchema = z.object({
  documentId: z.string(),
  blockId: z.string().nullable(),
  kind: z.string(),
  line: z.string(),
})

const Matches = z.array(MatchSchema)

async function newDocument(title: string): Promise<DocumentId> {
  const { status, body } = await call('POST', '/documents', { title })

  assert.equal(status, 201, JSON.stringify(body))

  return asId<'Document'>(DocumentSchema.parse(body.document).id)
}

type Match = {
  documentId: DocumentId
  blockId: string | null
  kind: string
  line: string
}

function matchesOf(body: JsonObject): Array<Match> {
  return Matches.parse(body.matches).map((one) => ({
    ...one,
    documentId: asId<'Document'>(one.documentId),
  }))
}

async function matches(query: string): Promise<Array<Match>> {
  const answer = await call('GET', `/documents/search?q=${encodeURIComponent(query)}`)

  assert.equal(answer.status, 200, JSON.stringify(answer.body))

  return matchesOf(answer.body)
}

async function bodyDocument(title: string, markdown: string) {
  const id = await newDocument(title)
  const one = replica(app, id, app.owner)

  await synced(one)
  writeBlocks(one.doc, parseMarkdown(markdown))

  return { id, close: () => one.close() }
}

void test('search finds a query inside a document body and returns the matched words', async () => {
  const document = await newDocument('Positioning')
  await newDocument('Release notes')
  const one = replica(app, document, app.owner)

  try {
    await synced(one)
    writeBlocks(
      one.doc,
      parseMarkdown(
        'Gaff keeps your writing on this device.\n\nWhether a shared document keeps a copy on the server, and what the window says when a key is missing. Read the sync notes.',
      ),
    )

    await waitFor('the body match', async () => {
      const answer = await call('GET', '/documents/search?q=sync%20NOTES')

      return Matches.parse(answer.body.matches).length === 1
    })

    const answer = await call('GET', '/documents/search?q=notes')
    const found = matchesOf(answer.body)

    assert.equal(answer.status, 200)
    assert.equal(found.length, 1)
    const [match] = found
    assert.ok(match)
    assert.equal(match.documentId, document)
    assert.equal(match.kind, 'text')
    assert.equal(
      match.line,
      'Whether a shared document keeps a copy on the server, and what the window says when a key is missing. Read the sync notes.',
    )
    assert.ok(match.blockId !== null && match.blockId.length > 0)

    // A cached search copy takes later edits as they land.
    writeBlocks(one.doc, parseMarkdown('A later line with kestrel.'))
    await waitFor('the later match', async () => (await matches('kestrel')).length === 1)

    // A name match is the client's own list, so the server answers no body match for a title word.
    const nameOnly = await call('GET', '/documents/search?q=release')

    assert.deepEqual(nameOnly.body.matches, [])

    const blank = await call('GET', '/documents/search?q=')

    assert.deepEqual(blank.body.matches, [])
  } finally {
    one.close()
  }
})

void test('search reads table cells and image alt text and returns the raw matching line', async () => {
  const table = await bodyDocument(
    'Alpha',
    '| Head | Other |\n| --- | --- |\n| first | zebrafish |',
  )
  const image = await bodyDocument('Beta', '![picture of zocalo](https://example.com/x.png)')
  const long = await bodyDocument('Gamma', `${'x'.repeat(80)} zanzibar ${'y'.repeat(80)}`)
  const titled = await bodyDocument('quokka title', 'quokka body')

  try {
    await waitFor('every body match', async () => {
      const seen = await Promise.all([
        matches('zebrafish'),
        matches('zocalo'),
        matches('zanzibar'),
        matches('body'),
      ])

      return seen.every((found) => found.length === 1)
    })

    const [cell] = await matches('zebrafish')

    assert.ok(cell)
    assert.equal(cell.documentId, table.id)
    assert.equal(cell.kind, 'table')
    assert.equal(cell.line, '| first | zebrafish |')
    assert.ok(cell.blockId !== null && cell.blockId.length > 0)

    const [alt] = await matches('zocalo')

    assert.ok(alt)
    assert.equal(alt.documentId, image.id)
    assert.equal(alt.kind, 'image')
    assert.equal(alt.line, 'picture of zocalo')

    const [longLine] = await matches('zanzibar')

    assert.ok(longLine)
    assert.equal(longLine.documentId, long.id)
    assert.equal(longLine.line, `${'x'.repeat(80)} zanzibar ${'y'.repeat(80)}`)

    // The title wins for a document whose name holds the query, so no body hit comes back.
    assert.deepEqual(await matches('quokka'), [])
    const [body] = await matches('body')

    assert.ok(body)
    assert.equal(body.documentId, titled.id)
  } finally {
    for (const document of [table, image, long, titled]) {
      document.close()
    }
  }
})
