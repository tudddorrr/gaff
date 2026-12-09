import type { EntityManager } from '@mikro-orm/sql'
import { jsonSchema, tool } from 'ai'
import { randomUUID } from 'node:crypto'
import type { DocumentId, UserId } from '../db/ids.ts'
import type { Room } from '../sync/server.ts'
import { recordSource, sourcesOf } from './provenance.ts'
import * as regions from './regions.ts'

// The key the client reads its text from, on both sides of the wire.
export const TEXT = 'content'

// A document long enough to fill a model's window is cut, and the model is told.
const READ_CHARS = 20_000

const MARKDOWN = jsonSchema<{ markdown: string }>({
  type: 'object',
  properties: { markdown: { type: 'string', description: 'Markdown to write.' } },
  required: ['markdown'],
  additionalProperties: false,
})

const REGION = jsonSchema<{ region: string; markdown: string }>({
  type: 'object',
  properties: {
    region: { type: 'string', description: 'The region id an earlier write reported.' },
    markdown: { type: 'string', description: 'Markdown to put in the region.' },
  },
  required: ['region', 'markdown'],
  additionalProperties: false,
})

const ONLY_REGION = jsonSchema<{ region: string }>({
  type: 'object',
  properties: { region: { type: 'string', description: 'The region id to remove.' } },
  required: ['region'],
  additionalProperties: false,
})

const NOTHING = jsonSchema<Record<string, never>>({
  type: 'object',
  properties: {},
  additionalProperties: false,
})

// Where one run writes, and who it writes as.
export type RunContext = {
  room: Room
  em: EntityManager
  document: DocumentId
  owner: UserId
  // The region this run wrote last, so an ask for sources names one block.
  last: string | null
}

// A block joins the text with one blank line, so it never runs into the word above it.
function gap(current: string): string {
  if (current === '' || current.endsWith('\n\n')) {
    return ''
  }

  return current.endsWith('\n') ? '\n' : '\n\n'
}

async function text(run: RunContext): Promise<string> {
  return run.room.read((doc) => doc.getText(TEXT).toJSON())
}

async function splice(run: RunContext, start: number, end: number, insert: string): Promise<void> {
  await run.room.transact((doc) => {
    const body = doc.getText(TEXT)

    if (end > start) {
      body.delete(start, end - start)
    }

    if (insert !== '') {
      body.insert(start, insert)
    }
  })
}

export function tools(run: RunContext) {
  return {
    read_document: tool({
      description: 'Read the whole document.',
      inputSchema: NOTHING,
      execute: async () => {
        const body = await text(run)

        return body.length > READ_CHARS ? `${body.slice(0, READ_CHARS)}\n[cut]` : body
      },
    }),
    insert_markdown: tool({
      description:
        'Append a block of markdown at the end of the document. Returns the region id that names the block.',
      inputSchema: MARKDOWN,
      execute: async ({ markdown }) => {
        const id = `r_${randomUUID()}`
        const current = await text(run)
        const body = gap(current)

        await run.room.transact((doc) => {
          doc
            .getText(TEXT)
            .insert(current.length, `${body}${regions.block({ owner: run.owner, id }, markdown)}`)
        })

        run.last = id
        await recordSource(run.em, {
          document: run.document,
          owner: run.owner,
          region: id,
          body: markdown,
        })

        return `wrote region ${id}`
      },
    }),
    replace_region: tool({
      description: 'Replace the markdown inside a region this agent wrote, keeping its markers.',
      inputSchema: REGION,
      execute: async ({ region, markdown }) => {
        const current = await text(run)
        const found = regions.find(current, region)

        if (found === null) {
          return `no region ${region} in the document`
        }

        const next = regions.block({ owner: run.owner, id: region }, markdown)

        await splice(run, found.start, found.end, next)

        run.last = region
        await recordSource(run.em, {
          document: run.document,
          owner: run.owner,
          region,
          body: markdown,
        })

        return `replaced region ${region}`
      },
    }),
    delete_region: tool({
      description: 'Remove a region this agent wrote, with its markers.',
      inputSchema: ONLY_REGION,
      execute: async ({ region }) => {
        const current = await text(run)
        const found = regions.find(current, region)

        if (found === null) {
          return `no region ${region} in the document`
        }

        await splice(run, found.start, found.end, '')

        return `removed region ${region}`
      },
    }),
    list_used_context: tool({
      description: 'Name the sources behind the block this run wrote last.',
      inputSchema: NOTHING,
      execute: async () => {
        if (run.last === null) {
          return 'this run has not written a block yet'
        }

        const sources = await sourcesOf(run.em, run.document, run.last)

        if (sources.every((source) => source.refs.length === 0)) {
          return `block ${run.last} came from no outside source`
        }

        return sources
          .flatMap((source) =>
            source.refs.map((ref) => `${ref.source} ${ref.externalId}: ${source.summary ?? ''}`),
          )
          .join('\n')
      },
    }),
  }
}
