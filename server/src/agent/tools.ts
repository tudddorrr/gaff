import type { EntityManager } from '@mikro-orm/sql'
import { jsonSchema, tool } from 'ai'
import { randomUUID } from 'node:crypto'
import * as Y from 'yjs'
import type { Ref } from '../connectors/trello.ts'
import type { AgentRunId, DocumentId, UserId } from '../db/ids.ts'
import type { StoredBlock } from '../sync/blocks.ts'
import type { Room } from '../sync/server.ts'
import { linkFor, listCards, readCard } from '../connectors/trello.ts'
import {
  BLOCKS,
  bareId,
  blockHandle,
  blockMap,
  newBlockId,
  parseMarkdown,
  readBlocks,
  toHandledMarkdown,
} from '../sync/blocks.ts'
import { LOCK_MS, lockBlocks, moveClaims, touchClaims, unlockBlocks } from './locks.ts'
import { recordSource, sourcesOf } from './sources.ts'

// A document long enough to fill a model's window is cut, and the model is told.
const READ_CHARS = 20_000
// A write streams into the room in pieces of about this many characters, on this pause, so
// every window watches the words arrive instead of one whole block landing at once.
const CHUNK_CHARS = 24
const TICK_MS = 30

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

type EditOp = {
  op: 'insert' | 'replace' | 'delete' | 'edit'
  after?: string
  block?: string
  from?: string
  to?: string
  find?: string
  replace?: string
  all?: boolean
  markdown?: string
}

const EDITS = jsonSchema<{ edits: EditOp[] }>({
  type: 'object',
  properties: {
    edits: {
      type: 'array',
      description: 'Changes to apply, in order. Every handle is checked before any change lands.',
      items: {
        type: 'object',
        properties: {
          op: {
            type: 'string',
            enum: ['insert', 'replace', 'delete', 'edit'],
            description:
              'insert takes after and markdown; replace takes block and markdown; delete takes from and optional to; edit takes block, find, replace and optional all.',
          },
          after: {
            type: 'string',
            description: 'Handle of the block to insert after. Omit to append.',
          },
          block: { type: 'string', description: 'Handle of the target block.' },
          from: { type: 'string', description: 'Handle where a delete range starts.' },
          to: { type: 'string', description: 'Handle where a delete range ends, inclusive.' },
          find: { type: 'string', description: 'Exact text to find inside the block.' },
          replace: { type: 'string', description: 'Text to put in place of find.' },
          all: { type: 'boolean', description: 'Replace every match of find in the block.' },
          markdown: { type: 'string', description: 'Markdown for insert or replace.' },
        },
        required: ['op'],
        additionalProperties: false,
      },
    },
  },
  required: ['edits'],
  additionalProperties: false,
})

const LOCK_RANGE = jsonSchema<{ from: string; to?: string }>({
  type: 'object',
  properties: {
    from: { type: 'string', description: 'Handle of the first block to lock.' },
    to: {
      type: 'string',
      description: 'Handle of the last block to lock, inclusive. Defaults to from.',
    },
  },
  required: ['from'],
  additionalProperties: false,
})

const UNLOCK_RANGE = jsonSchema<{ from?: string; to?: string }>({
  type: 'object',
  properties: {
    from: { type: 'string', description: 'Handle of the first block to unlock.' },
    to: {
      type: 'string',
      description: 'Handle of the last block to unlock, inclusive. Defaults to from.',
    },
  },
  additionalProperties: false,
})

// Where a step lands in the document, by the words already standing there or about to stand
// there. The client words it, and a step that changes nothing carries none.
export type Place = { kind: 'heading' | 'block' | 'end'; text?: string }

// Where one run writes, and who it writes as.
export type RunContext = {
  room: Room
  em: EntityManager
  document: DocumentId
  owner: UserId
  runId: AgentRunId
  // The agent's name, so the room can say who is writing.
  name: string
  // The region this run wrote last, so an ask for sources names one block.
  last: string | null
  // The card the run read last, which the next block it writes came from, and no block after.
  from: Ref | null
  // Reports the step the run is on, and where it lands when it changes the document. The line
  // is the block index the write starts at, and None on a step that changes no block.
  progress: (step: string, place?: Place, line?: number) => Promise<void>
}

async function blocksOf(run: RunContext) {
  return run.room.read((doc) => readBlocks(doc))
}

function resolve(
  blocks: StoredBlock[],
  handle: string,
): { index: number; block: StoredBlock } | { error: string } {
  const want = bareId(handle.trim().replace(/^b:/, ''))

  if (want.length < 4 || !/^[a-f0-9]+$/.test(want)) {
    return { error: `no block ${handle} in the document` }
  }

  const found = blocks.flatMap((block, index) =>
    bareId(block.id).startsWith(want) ? [{ index, block }] : [],
  )

  if (found.length === 0) return { error: `no block ${handle} in the document` }
  if (found.length > 1) return { error: `block handle ${handle} is ambiguous` }

  return found[0] as { index: number; block: StoredBlock }
}

// The text in pieces that break only after a word, so a chunk never ends mid-word.
function chunks(text: string): string[] {
  const out: string[] = []
  let piece = ''

  for (const token of text.match(/\S+\s*|\s+/g) ?? []) {
    piece += token

    if (piece.length >= CHUNK_CHARS) {
      out.push(piece)
      piece = ''
    }
  }

  if (piece !== '') {
    out.push(piece)
  }

  return out
}

function tick(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, TICK_MS))
}

// The block as it first lands: its first chunk is already in it, so a block with words never
// stands empty while it streams.
function placed(block: StoredBlock): StoredBlock {
  return { ...block, text: chunks(block.text)[0] ?? '' }
}

// Appends the rest of each block's text chunk by chunk at its place in the array, one
// transaction per chunk.
async function stream(run: RunContext, at: number, blocks: StoredBlock[]): Promise<void> {
  for (const [index, block] of blocks.entries()) {
    for (const piece of chunks(block.text).slice(1)) {
      await tick()
      await run.room.transact((doc) => {
        const item = doc.getArray(BLOCKS).get(at + index)

        if (!(item instanceof Y.Map)) {
          return
        }

        const text = item.get('text')

        if (text instanceof Y.Text) {
          text.insert(text.length, piece)
        }
      })
    }
  }
}

function firstLine(block: StoredBlock | undefined): string {
  return block?.text.split('\n')[0]?.trim() ?? ''
}

function headingAbove(blocks: StoredBlock[], at: number): string | undefined {
  for (let index = at - 1; index >= 0; index--) {
    const block = blocks[index] as StoredBlock

    if (block.kind.startsWith('heading')) {
      const text = firstLine(block)

      if (text !== '') return text
    }
  }

  return undefined
}

function placeOf(written: StoredBlock[], above: StoredBlock[], at: number): Place {
  const text = firstLine(written[0])

  if (text !== '') {
    const first = written[0] as StoredBlock

    return { kind: first.kind.startsWith('heading') ? 'heading' : 'block', text }
  }

  const heading = headingAbove(above, at)

  return heading === undefined ? { kind: 'end' } : { kind: 'heading', text: heading }
}

function regionBlocks(markdown: string, region: string, owner: UserId) {
  const parsed = parseMarkdown(markdown, undefined, { region, owner })

  return parsed.length > 0
    ? parsed
    : [{ id: newBlockId(), kind: 'text' as const, text: '', region, owner }]
}

function countMatches(text: string, find: string): number {
  if (find === '') return 0

  let count = 0
  let at = 0

  while (at <= text.length) {
    const found = text.indexOf(find, at)

    if (found === -1) break

    count += 1
    at = found + find.length
  }

  return count
}

function replaceMatches(text: string, find: string, replacement: string, all: boolean): string {
  if (all) return text.split(find).join(replacement)

  const at = text.indexOf(find)

  return at === -1 ? text : text.slice(0, at) + replacement + text.slice(at + find.length)
}

type Planned =
  | { kind: 'insert'; after: string | null; markdown: string }
  | { kind: 'replace'; block: StoredBlock; markdown: string; index: number }
  | { kind: 'delete'; from: StoredBlock; to: StoredBlock; blocks: StoredBlock[]; index: number }
  | { kind: 'edit'; block: StoredBlock; text: string; index: number }

// Checks every edit against the document as read, so one bad handle or ambiguous snippet stops
// the whole batch before anything lands.
function plan(blocks: StoredBlock[], edits: EditOp[]): { ops: Planned[] } | { error: string } {
  if (edits.length === 0) return { error: 'no edits were given' }

  const touched = new Set<string>()
  const ops: Planned[] = []

  const claim = (block: StoredBlock): string | null => {
    if (touched.has(block.id)) return 'edits target the same block twice'
    touched.add(block.id)
    return null
  }

  for (const edit of edits) {
    if (edit.op === 'insert') {
      const markdown = edit.markdown ?? ''

      if (markdown.trim() === '') return { error: 'insert needs markdown' }

      if (edit.after === undefined) {
        ops.push({ kind: 'insert', after: null, markdown })
        continue
      }

      const found = resolve(blocks, edit.after)
      if ('error' in found) return found

      if (touched.has(found.block.id)) return { error: 'edits target the same block twice' }

      ops.push({ kind: 'insert', after: found.block.id, markdown })
      continue
    }

    if (edit.op === 'replace') {
      if (edit.block === undefined) return { error: 'replace needs a block handle' }

      const found = resolve(blocks, edit.block)
      if ('error' in found) return found

      const duplicate = claim(found.block)
      if (duplicate !== null) return { error: duplicate }

      if ((edit.markdown ?? '').trim() === '') return { error: 'replace needs markdown' }

      ops.push({
        kind: 'replace',
        block: found.block,
        markdown: edit.markdown ?? '',
        index: found.index,
      })
      continue
    }

    if (edit.op === 'edit') {
      if (edit.block === undefined || edit.find === undefined || edit.replace === undefined) {
        return { error: 'edit needs block, find and replace' }
      }

      if (edit.find === '') return { error: 'find cannot be empty' }

      const found = resolve(blocks, edit.block)
      if ('error' in found) return found

      const duplicate = claim(found.block)
      if (duplicate !== null) return { error: duplicate }

      const count = countMatches(found.block.text, edit.find)

      if (count === 0) return { error: `no match for find in block ${edit.block}` }
      if (count > 1 && edit.all !== true) {
        return {
          error: `find appears ${count} times in block ${edit.block}; set all to replace every match`,
        }
      }

      ops.push({
        kind: 'edit',
        block: found.block,
        text: replaceMatches(found.block.text, edit.find, edit.replace, edit.all === true),
        index: found.index,
      })
      continue
    }

    if (edit.op === 'delete') {
      if (edit.from === undefined) return { error: 'delete needs a from handle' }

      const from = resolve(blocks, edit.from)
      if ('error' in from) return from

      const to = edit.to === undefined ? from : resolve(blocks, edit.to)
      if ('error' in to) return to

      if (from.index > to.index) return { error: 'delete from comes after to' }

      const target = blocks.slice(from.index, to.index + 1)

      for (const block of target) {
        const duplicate = claim(block)
        if (duplicate !== null) return { error: duplicate }
      }

      ops.push({
        kind: 'delete',
        from: from.block,
        to: to.block,
        blocks: target,
        index: from.index,
      })
      continue
    }

    return { error: `unknown edit op ${String(edit.op)}` }
  }

  return { ops }
}

export function tools(run: RunContext) {
  return {
    read_document: tool({
      description:
        'Read the whole document. Every block is prefixed with a handle like [b:3f9a2c81] that edit_document and the lock tools take.',
      inputSchema: NOTHING,
      execute: async () => {
        await run.progress('read_document')
        const body = toHandledMarkdown(await blocksOf(run))

        return body.length > READ_CHARS ? `${body.slice(0, READ_CHARS)}\n[cut]` : body
      },
    }),
    edit_document: tool({
      description:
        'Change the document in one batch. Ops: insert after a handle or at the end, replace one block, delete one block or range, edit exact text inside a block. Every handle is checked before any edit lands.',
      inputSchema: EDITS,
      execute: async ({ edits }) => {
        const live = await blocksOf(run)
        const planned = plan(live, edits)

        if ('error' in planned) return planned.error

        const results: string[] = []

        await run.room.transact((doc) => touchClaims(doc, run.runId, Date.now() + LOCK_MS))

        for (const op of planned.ops) {
          if (op.kind === 'insert') {
            // The lone blank block a new document opens on gives way to the first write.
            const only = live[0]
            const alone =
              op.after === null &&
              live.length === 1 &&
              only !== undefined &&
              only.kind === 'text' &&
              only.text.trim() === ''
            const at = alone
              ? 0
              : op.after === null
                ? live.length
                : live.findIndex((block) => block.id === op.after) + 1
            const region = `r_${randomUUID()}`
            const parsed = regionBlocks(op.markdown, region, run.owner)

            await run.progress('insert_markdown', placeOf(parsed, live, at), at)
            await run.room.transact((doc) => {
              const array = doc.getArray(BLOCKS)

              array.insert(
                at,
                parsed.map((block) => blockMap(placed(block))),
              )

              if (alone) array.delete(parsed.length, 1)
            })
            await stream(run, at, parsed)
            await run.room.transact((doc) => {
              moveClaims(doc, run.runId, [], {
                anchor: op.after,
                blocks: parsed.map((block) => block.id),
              })
            })

            if (alone) live.splice(0, 1)
            live.splice(at, 0, ...parsed)
            const added = parsed.map((block) => blockHandle(block.id, live)).join(' ')

            await recordSource(run.em, {
              document: run.document,
              owner: run.owner,
              region,
              body: op.markdown,
              refs: run.from === null ? [] : [run.from],
            })
            run.last = region
            run.from = null
            results.push(`wrote region ${region} blocks ${added}`)
            continue
          }

          if (op.kind === 'replace') {
            const at = live.findIndex((block) => block.id === op.block.id)
            const region = `r_${randomUUID()}`
            const parsed = regionBlocks(op.markdown, region, run.owner)
            const old = op.block.id

            await run.progress('replace_region', placeOf(parsed, live, at), at)
            await run.room.transact((doc) => {
              const array = doc.getArray(BLOCKS)

              array.delete(at, 1)
              array.insert(
                at,
                parsed.map((block) => blockMap(placed(block))),
              )
            })
            await stream(run, at, parsed)
            live.splice(at, 1, ...parsed)
            const added = parsed.map((block) => block.id)
            await run.room.transact((doc) => {
              moveClaims(doc, run.runId, [old], { anchor: null, blocks: added })
            })

            const handles = parsed.map((block) => blockHandle(block.id, live)).join(' ')
            await recordSource(run.em, {
              document: run.document,
              owner: run.owner,
              region,
              body: op.markdown,
              refs: run.from === null ? [] : [run.from],
            })
            run.last = region
            run.from = null
            results.push(`wrote region ${region} blocks ${handles}`)
            continue
          }

          if (op.kind === 'delete') {
            const at = live.findIndex((block) => block.id === op.from.id)

            await run.progress('delete_region', placeOf(op.blocks, live, at), at)
            await run.room.transact((doc) => {
              doc.getArray(BLOCKS).delete(at, op.blocks.length)
              moveClaims(
                doc,
                run.runId,
                op.blocks.map((block) => block.id),
                { anchor: null, blocks: [] },
              )
            })
            live.splice(at, op.blocks.length)
            results.push(`removed ${op.blocks.length} blocks`)
            continue
          }

          const at = live.findIndex((block) => block.id === op.block.id)
          const region = `r_${randomUUID()}`
          const next: StoredBlock = {
            ...op.block,
            text: op.text,
            region,
            owner: run.owner,
          }

          await run.progress('edit_block', placeOf([next], live, at), at)
          await run.room.transact((doc) => {
            const item = doc.getArray(BLOCKS).get(at)

            if (!(item instanceof Y.Map)) return

            const text = item.get('text')

            if (text instanceof Y.Text) {
              const current = text.toJSON()

              if (op.text !== current) {
                text.delete(0, text.length)
                text.insert(0, op.text)
              }
            }

            item.set('region', region)
            item.set('owner', run.owner)
          })
          live[at] = next
          await recordSource(run.em, {
            document: run.document,
            owner: run.owner,
            region,
            body: op.text,
            refs: run.from === null ? [] : [run.from],
          })
          run.last = region
          run.from = null
          results.push(`wrote region ${region} blocks ${blockHandle(op.block.id, live)}`)
        }

        return results.join('\n')
      },
    }),
    lock_blocks: tool({
      description:
        'Claim a block or inclusive range for this run, so people and other runs cannot edit those blocks while it works.',
      inputSchema: LOCK_RANGE,
      execute: async ({ from, to }) => {
        const blocks = await blocksOf(run)
        const start = resolve(blocks, from)

        if ('error' in start) return start.error

        const end = to === undefined ? start : resolve(blocks, to)

        if ('error' in end) return end.error
        if (start.index > end.index) return 'lock from comes after to'

        const target = blocks.slice(start.index, end.index + 1)
        const ids = target.map((block) => block.id)

        await run.progress('lock_blocks', placeOf(target, blocks, start.index), start.index)

        let conflict = false

        await run.room.transact((doc) => {
          const outcome = lockBlocks(doc, {
            runId: run.runId,
            ownerId: run.owner,
            blocks: ids,
            until: Date.now() + LOCK_MS,
          })

          conflict = 'conflict' in outcome
        })

        if (conflict) return `block ${from} is locked by another run`

        return `locked ${ids.length} blocks`
      },
    }),
    unlock_blocks: tool({
      description:
        'Release this run claim on a block or range, or every claim this run holds when no range is given.',
      inputSchema: UNLOCK_RANGE,
      execute: async ({ from, to }) => {
        if (from === undefined && to !== undefined) return 'unlock to needs from'

        const blocks = await blocksOf(run)
        let ids: string[] | null = null

        if (from !== undefined) {
          const start = resolve(blocks, from)

          if ('error' in start) return start.error

          const end = to === undefined ? start : resolve(blocks, to)

          if ('error' in end) return end.error
          if (start.index > end.index) return 'unlock from comes after to'

          ids = blocks.slice(start.index, end.index + 1).map((block) => block.id)
        }

        await run.progress('unlock_blocks')
        const released = await run.room.transact((doc) => unlockBlocks(doc, run.runId, ids))

        return `released ${released} blocks`
      },
    }),
    read_trello_card: tool({
      description:
        'Read a Trello card as markdown, and name it as the source of the next block you write.',
      inputSchema: CARD_LINK,
      execute: async ({ link }) => {
        await run.progress('read_trello_card')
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
        await run.progress('list_trello_cards')
        const cards = await listCards(run.em, run.owner, board, list ?? null)

        return cards.ok ? cards.markdown : cards.said
      },
    }),
    list_used_context: tool({
      description: 'Name the sources behind the block this run wrote last.',
      inputSchema: NOTHING,
      execute: async () => {
        await run.progress('list_used_context')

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
              const where = linkFor(ref.source, ref.externalId) ?? `${ref.source} ${ref.externalId}`

              return `${where}: ${source.summary ?? ''}`
            }),
          )
          .join('\n')
      },
    }),
  }
}
