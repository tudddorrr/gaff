import { jsonSchema, tool } from 'ai'
import { randomUUID } from 'node:crypto'
import type { StoredBlock } from '../../sync/blocks.ts'
import type { RunContext } from './context.ts'
import {
  BLOCKS,
  blockHandle,
  blockMap,
  isMap,
  isText,
  readBlocks,
  toHandledMarkdown,
} from '../../sync/blocks.ts'
import { LOCK_MS, lockBlocks, moveClaims, touchClaims, unlockBlocks } from '../locks.ts'
import { recordSource } from '../sources.ts'
import { NOTHING } from './context.ts'
import { EDITS, placed, placeOf, plan, regionBlocks, resolve, stream } from './edit.ts'

// A document long enough to fill a model's window is cut, and the model is told.
const READ_CHARS = 20_000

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

async function blocksOf(run: RunContext) {
  return run.room.read((doc) => readBlocks(doc))
}

export function documentTools(run: RunContext) {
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

        if ('error' in planned) {
          return planned.error
        }

        const results: Array<string> = []

        await run.room.transact((doc) => touchClaims(doc, run.runId, Date.now() + LOCK_MS))

        for (const op of planned.ops) {
          if (op.kind === 'insert') {
            // The lone blank block a new document opens on gives way to the first write.
            const only = live[0]
            const alone =
              (op.after === null || op.after === only?.id) &&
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

              if (alone) {
                array.delete(parsed.length, 1)
              }
            })
            await stream(run, at, parsed)
            await run.room.transact((doc) => {
              moveClaims({
                doc,
                runId: run.runId,
                removed: [],
                added: { anchor: op.after, blocks: parsed.map((block) => block.id) },
              })
            })

            if (alone) {
              live.splice(0, 1)
            }
            live.splice(at, 0, ...parsed)
            const added = parsed.map((block) => blockHandle(block.id, live)).join(' ')

            await recordSource(run.em, {
              document: run.document,
              owner: run.owner,
              region,
              body: op.markdown,
              refs: run.refs,
            })
            run.last = region
            run.refs = []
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
              moveClaims({
                doc,
                runId: run.runId,
                removed: [old],
                added: { anchor: null, blocks: added },
              })
            })

            const handles = parsed.map((block) => blockHandle(block.id, live)).join(' ')
            await recordSource(run.em, {
              document: run.document,
              owner: run.owner,
              region,
              body: op.markdown,
              refs: run.refs,
            })
            run.last = region
            run.refs = []
            results.push(`wrote region ${region} blocks ${handles}`)
            continue
          }

          if (op.kind === 'delete') {
            const at = live.findIndex((block) => block.id === op.from.id)

            await run.progress('delete_region', placeOf(op.blocks, live, at), at)
            await run.room.transact((doc) => {
              doc.getArray(BLOCKS).delete(at, op.blocks.length)
              moveClaims({
                doc,
                runId: run.runId,
                removed: op.blocks.map((block) => block.id),
                added: { anchor: null, blocks: [] },
              })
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

            if (!isMap(item)) {
              return
            }

            const text = item.get('text')

            if (isText(text)) {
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
            refs: run.refs,
          })
          run.last = region
          run.refs = []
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

        if ('error' in start) {
          return start.error
        }

        const end = to === undefined ? start : resolve(blocks, to)

        if ('error' in end) {
          return end.error
        }
        if (start.index > end.index) {
          return 'lock from comes after to'
        }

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

        if (conflict) {
          return `block ${from} is locked by another run`
        }

        return `locked ${ids.length} blocks`
      },
    }),
    unlock_blocks: tool({
      description:
        'Release this run claim on a block or range, or every claim this run holds when no range is given.',
      inputSchema: UNLOCK_RANGE,
      execute: async ({ from, to }) => {
        if (from === undefined && to !== undefined) {
          return 'unlock to needs from'
        }

        const blocks = await blocksOf(run)
        let ids: Array<string> | null = null

        if (from !== undefined) {
          const start = resolve(blocks, from)

          if ('error' in start) {
            return start.error
          }

          const end = to === undefined ? start : resolve(blocks, to)

          if ('error' in end) {
            return end.error
          }
          if (start.index > end.index) {
            return 'unlock from comes after to'
          }

          ids = blocks.slice(start.index, end.index + 1).map((block) => block.id)
        }

        await run.progress('unlock_blocks')
        const released = await run.room.transact((doc) => unlockBlocks(doc, run.runId, ids))

        return `released ${released} blocks`
      },
    }),
  }
}
