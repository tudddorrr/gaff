import type { EntityManager } from '@mikro-orm/sql'
import { jsonSchema, tool } from 'ai'
import { randomUUID } from 'node:crypto'
import type { Ref } from '../connectors/trello.ts'
import type { DocumentId, UserId } from '../db/ids.ts'
import type { Room } from '../sync/server.ts'
import { linkFor, listCards, readCard } from '../connectors/trello.ts'
import * as regions from './regions.ts'
import { recordSource, sourcesOf } from './sources.ts'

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

const CARD_LINK = jsonSchema<{ link: string }>({
  type: 'object',
  properties: {
    link: { type: 'string', description: 'The Trello card link the person pasted.' },
  },
  required: ['link'],
  additionalProperties: false,
})

const BOARD_LINK = jsonSchema<{ board: string; list?: string }>({
  type: 'object',
  properties: {
    board: { type: 'string', description: 'The Trello board link.' },
    list: { type: 'string', description: 'Only the cards in the list with this name.' },
  },
  required: ['board'],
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
  // The card the run read last, which the next block it writes came from, and no block after.
  from: Ref | null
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
          refs: run.from === null ? [] : [run.from],
        })
        run.from = null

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
          refs: run.from === null ? [] : [run.from],
        })
        run.from = null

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
    read_trello_card: tool({
      description:
        'Read a Trello card as markdown, and name it as the source of the next block you write.',
      inputSchema: CARD_LINK,
      execute: async ({ link }) => {
        const card = await readCard(run.em, run.owner, link)

        if (!card.ok) {
          return card.said
        }

        run.from = card.ref

        return card.markdown
      },
    }),
    list_trello_cards: tool({
      description: 'List the open cards of a Trello board, grouped by list. Gives names and links.',
      inputSchema: BOARD_LINK,
      execute: async ({ board, list }) => {
        const cards = await listCards(run.em, run.owner, board, list ?? null)

        return cards.ok ? cards.markdown : cards.said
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
            source.refs.map((ref) => {
              // A card is named by its link, so the answer can be quoted in the document.
              const where = linkFor(ref.source, ref.externalId) ?? `${ref.source} ${ref.externalId}`

              return `${where}: ${source.summary ?? ''}`
            }),
          )
          .join('\n')
      },
    }),
  }
}
