import { jsonSchema } from 'ai'
import type { UserId } from '../../db/ids.ts'
import type { StoredBlock } from '../../sync/blocks.ts'
import type { Place, RunContext } from './context.ts'
import { BLOCKS, bareId, isMap, isText, newBlockId, parseMarkdown } from '../../sync/blocks.ts'

export type EditOp = {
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

export const EDITS = jsonSchema<{ edits: Array<EditOp> }>({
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

// The text in pieces that break only after a word, so a chunk never ends mid-word.
// A write streams into the room in pieces of about this many characters, on this pause, so
// every window watches the words arrive instead of one whole block landing at once.
const CHUNK_CHARS = 24
const TICK_MS = 30

function chunks(text: string): Array<string> {
  const out: Array<string> = []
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
  return new Promise((resolve) => {
    setTimeout(resolve, TICK_MS)
  })
}

// The block as it first lands: its first chunk is already in it, so a block with words never
// stands empty while it streams.
export function placed(block: StoredBlock): StoredBlock {
  return { ...block, text: chunks(block.text)[0] ?? '' }
}

// Appends the rest of each block's text chunk by chunk at its place in the array, one
// transaction per chunk.
export async function stream(
  run: RunContext,
  at: number,
  blocks: Array<StoredBlock>,
): Promise<void> {
  for (const [index, block] of blocks.entries()) {
    for (const piece of chunks(block.text).slice(1)) {
      await tick()
      await run.room.transact((doc) => {
        const item = doc.getArray(BLOCKS).get(at + index)

        if (!isMap(item)) {
          return
        }

        const text = item.get('text')

        if (isText(text)) {
          text.insert(text.length, piece)
        }
      })
    }
  }
}

function firstLine(block: StoredBlock | undefined): string {
  return block?.text.split('\n')[0]?.trim() ?? ''
}

function headingAbove(blocks: Array<StoredBlock>, at: number): string | undefined {
  for (let index = at - 1; index >= 0; index--) {
    const block = blocks[index]

    if (block !== undefined && block.kind.startsWith('heading')) {
      const text = firstLine(block)

      if (text !== '') {
        return text
      }
    }
  }

  return undefined
}

export function placeOf(written: Array<StoredBlock>, above: Array<StoredBlock>, at: number): Place {
  const first = written[0]
  const text = firstLine(first)

  if (first !== undefined && text !== '') {
    return { kind: first.kind.startsWith('heading') ? 'heading' : 'block', text }
  }

  const heading = headingAbove(above, at)

  return heading === undefined ? { kind: 'end' } : { kind: 'heading', text: heading }
}

export function regionBlocks(markdown: string, region: string, owner: UserId) {
  // The model never writes the block marker, so any marker in its text stays words.
  const parsed = parseMarkdown(markdown.replaceAll('<!--', '<!--\u200b'), undefined, {
    region,
    owner,
  })

  return parsed.length > 0
    ? parsed
    : [{ id: newBlockId(), kind: 'text' as const, text: '', region, owner }]
}

function countMatches(text: string, find: string): number {
  if (find === '') {
    return 0
  }

  let count = 0
  let at = 0

  while (at <= text.length) {
    const found = text.indexOf(find, at)

    if (found === -1) {
      break
    }

    count += 1
    at = found + find.length
  }

  return count
}

function replaceMatches({
  text,
  find,
  replacement,
  all,
}: {
  text: string
  find: string
  replacement: string
  all: boolean
}): string {
  if (all) {
    return text.split(find).join(replacement)
  }

  const at = text.indexOf(find)

  return at === -1 ? text : text.slice(0, at) + replacement + text.slice(at + find.length)
}

// A handle names one block, or the start of one, as the person saw it.
export function resolve(
  blocks: Array<StoredBlock>,
  handle: string,
): { index: number; block: StoredBlock } | { error: string } {
  const want = bareId(handle.trim().replace(/^b:/, ''))

  if (want.length < 4 || !/^[a-f0-9]+$/.test(want)) {
    return { error: `no block ${handle} in the document` }
  }

  const found = blocks.flatMap((block, index) =>
    bareId(block.id).startsWith(want) ? [{ index, block }] : [],
  )

  const one = found[0]

  if (one === undefined) {
    return { error: `no block ${handle} in the document` }
  }
  if (found.length > 1) {
    return { error: `block handle ${handle} is ambiguous` }
  }

  return one
}

type Planned =
  | { kind: 'insert'; after: string | null; markdown: string }
  | { kind: 'replace'; block: StoredBlock; markdown: string; index: number }
  | {
      kind: 'delete'
      from: StoredBlock
      to: StoredBlock
      blocks: Array<StoredBlock>
      index: number
    }
  | { kind: 'edit'; block: StoredBlock; text: string; index: number }

// Checks every edit against the document as read, so one bad handle or ambiguous snippet stops
// the whole batch before anything lands.
export function plan(
  blocks: Array<StoredBlock>,
  edits: Array<EditOp>,
): { ops: Array<Planned> } | { error: string } {
  if (edits.length === 0) {
    return { error: 'no edits were given' }
  }

  const touched = new Set<string>()
  const ops: Array<Planned> = []

  const claim = (block: StoredBlock): string | null => {
    if (touched.has(block.id)) {
      return 'edits target the same block twice'
    }
    touched.add(block.id)
    return null
  }

  for (const edit of edits) {
    if (edit.op === 'insert') {
      const markdown = edit.markdown ?? ''

      if (markdown.trim() === '') {
        return { error: 'insert needs markdown' }
      }

      if (edit.after === undefined) {
        ops.push({ kind: 'insert', after: null, markdown })
        continue
      }

      const found = resolve(blocks, edit.after)
      if ('error' in found) {
        return found
      }

      if (touched.has(found.block.id)) {
        return { error: 'edits target the same block twice' }
      }

      ops.push({ kind: 'insert', after: found.block.id, markdown })
      continue
    }

    if (edit.op === 'replace') {
      if (edit.block === undefined) {
        return { error: 'replace needs a block handle' }
      }

      const found = resolve(blocks, edit.block)
      if ('error' in found) {
        return found
      }

      const duplicate = claim(found.block)
      if (duplicate !== null) {
        return { error: duplicate }
      }

      if ((edit.markdown ?? '').trim() === '') {
        return { error: 'replace needs markdown' }
      }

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

      if (edit.find === '') {
        return { error: 'find cannot be empty' }
      }

      const found = resolve(blocks, edit.block)
      if ('error' in found) {
        return found
      }

      const duplicate = claim(found.block)
      if (duplicate !== null) {
        return { error: duplicate }
      }

      const count = countMatches(found.block.text, edit.find)

      if (count === 0) {
        return { error: `no match for find in block ${edit.block}` }
      }
      if (count > 1 && edit.all !== true) {
        return {
          error: `find appears ${count} times in block ${edit.block}; set all to replace every match`,
        }
      }

      ops.push({
        kind: 'edit',
        block: found.block,
        text: replaceMatches({
          text: found.block.text,
          find: edit.find,
          replacement: edit.replace,
          all: edit.all === true,
        }),
        index: found.index,
      })
      continue
    }

    if (edit.op === 'delete') {
      if (edit.from === undefined) {
        return { error: 'delete needs a from handle' }
      }

      const from = resolve(blocks, edit.from)
      if ('error' in from) {
        return from
      }

      const to = edit.to === undefined ? from : resolve(blocks, edit.to)
      if ('error' in to) {
        return to
      }

      if (from.index > to.index) {
        return { error: 'delete from comes after to' }
      }

      const target = blocks.slice(from.index, to.index + 1)

      for (const block of target) {
        const duplicate = claim(block)
        if (duplicate !== null) {
          return { error: duplicate }
        }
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
