import { randomUUID } from 'node:crypto'
import * as Y from 'yjs'

// The Y.Array a document's blocks live in, named the same in crates/gaff/src/sync.rs.
export const BLOCKS = 'blocks'

// The Y.Text documents held before blocks, kept only so an old document migrates once.
export const LEGACY_TEXT = 'content'

export type BlockKind =
  | 'text'
  | 'heading1'
  | 'heading2'
  | 'heading3'
  | 'heading4'
  | 'heading5'
  | 'heading6'
  | 'bullet'
  | 'numbered'
  | 'quote'
  | 'code'
  | 'table'
  | 'image'
  | 'video'

export type StoredBlock = {
  id: string
  kind: BlockKind
  text: string
  // The agent region a block written by a run belongs to, and who owns it.
  region?: string
  owner?: string
  alt?: string
}

export type RegionMark = { region: string; owner: string }

const AGENT_OPEN = /^<!-- agent owner:(\S+) id:(\S+) -->$/
const AGENT_CLOSE = '<!-- /agent -->'

function isAgentMarker(line: string): boolean {
  const trimmed = line.trim()

  return trimmed === AGENT_CLOSE || AGENT_OPEN.test(trimmed)
}

// A block written before markers were kept as metadata can still hold a marker line in its
// text. The line goes whole, and the blank line it stood on goes with it.
export function stripAgentMarkers(text: string): string {
  const lines = text.split('\n')
  const kept = lines.filter((line) => !isAgentMarker(line))

  if (kept.length === lines.length) return text

  return kept.join('\n').replace(/^\n+|\n+$/g, '')
}
const HEADING = /^(#{1,6})\s+(.*?)\s*$/
const HEADING_EMPTY = /^(#{1,6})\s*$/
const BULLET = /^[-*+]\s+(.*)$/
const NUMBERED = /^\d+\.\s+(.*)$/
const QUOTE = /^>\s?(.*)$/
const IMAGE = /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)\s*$/
const VIDEO = /^https?:\/\/(?:www\.)?(?:youtube\.com|youtu\.be|vimeo\.com)\/\S+$/
const TABLE_HEAD = /^\|.*\|\s*$/
const TABLE_RULE = /^\|?[\s:|-]+\|?$/

export function newBlockId(): string {
  return `b_${randomUUID()}`
}

function startsBlock(line: string): boolean {
  return (
    AGENT_OPEN.test(line.trim()) ||
    line.startsWith('```') ||
    HEADING.test(line) ||
    HEADING_EMPTY.test(line) ||
    BULLET.test(line) ||
    NUMBERED.test(line) ||
    QUOTE.test(line) ||
    IMAGE.test(line) ||
    VIDEO.test(line)
  )
}

// Markdown into blocks. A blank line separates blocks and is not kept: the client puts the air
// between blocks back when it draws them.
export function parseMarkdown(
  markdown: string,
  makeId: () => string = newBlockId,
  mark?: RegionMark,
): StoredBlock[] {
  const lines = markdown.split('\n')
  const lineAt = (index: number) => lines[index] ?? ''
  const out: StoredBlock[] = []
  let at = 0

  const push = (kind: BlockKind, text: string, extra?: Partial<StoredBlock>) => {
    out.push({
      id: makeId(),
      kind,
      text,
      ...(mark === undefined ? {} : { region: mark.region, owner: mark.owner }),
      ...extra,
    })
  }

  while (at < lines.length) {
    const line = lineAt(at)

    if (line.trim() === '') {
      at += 1
      continue
    }

    const region = AGENT_OPEN.exec(line.trim())

    if (region !== null) {
      const body: string[] = []

      at += 1
      while (at < lines.length && lineAt(at).trim() !== AGENT_CLOSE) {
        body.push(lineAt(at))
        at += 1
      }
      at += 1

      out.push(...parseMarkdown(body.join('\n'), makeId, { region: region[2]!, owner: region[1]! }))
      continue
    }

    // A closing marker with no opening marker in front of it is no words of the document.
    if (line.trim() === AGENT_CLOSE) {
      at += 1
      continue
    }

    if (line.startsWith('```')) {
      const body: string[] = []

      at += 1
      while (at < lines.length && !lineAt(at).startsWith('```')) {
        body.push(lineAt(at))
        at += 1
      }
      at += 1

      push('code', body.join('\n'))
      continue
    }

    const heading = HEADING.exec(line) ?? HEADING_EMPTY.exec(line)

    if (heading !== null) {
      push(`heading${heading[1]!.length}` as BlockKind, heading[2] ?? '')
      at += 1
      continue
    }

    const image = IMAGE.exec(line)

    if (image !== null) {
      push('image', image[2]!, { alt: image[1]! })
      at += 1
      continue
    }

    if (VIDEO.test(line.trim())) {
      push('video', line.trim())
      at += 1
      continue
    }

    if (TABLE_HEAD.test(line) && at + 1 < lines.length && TABLE_RULE.test(lineAt(at + 1))) {
      const body: string[] = []

      while (at < lines.length && TABLE_HEAD.test(lineAt(at))) {
        body.push(lineAt(at))
        at += 1
      }

      push('table', body.join('\n'))
      continue
    }

    if (QUOTE.test(line)) {
      const body: string[] = []

      while (at < lines.length && QUOTE.test(lineAt(at))) {
        body.push(QUOTE.exec(lineAt(at))![1]!)
        at += 1
      }

      push('quote', body.join('\n'))
      continue
    }

    const bullet = BULLET.exec(line)

    if (bullet !== null) {
      push('bullet', bullet[1]!)
      at += 1
      continue
    }

    const numbered = NUMBERED.exec(line)

    if (numbered !== null) {
      push('numbered', numbered[1]!)
      at += 1
      continue
    }

    const body: string[] = []

    while (
      at < lines.length &&
      lineAt(at).trim() !== '' &&
      !startsBlock(lineAt(at)) &&
      !isAgentMarker(lineAt(at))
    ) {
      body.push(lineAt(at))
      at += 1
    }

    push('text', body.join('\n'))
  }

  return out
}

function blankBlock(block: StoredBlock): boolean {
  const text = block.kind === 'code' ? block.text : stripAgentMarkers(block.text)

  return text.trim() === '' && block.kind !== 'image' && block.kind !== 'video'
}

function blockMarkdown(block: StoredBlock, numberedAt: number): string {
  if (blankBlock(block)) return ''

  const text = block.kind === 'code' ? block.text : stripAgentMarkers(block.text)
  const lines = text.split('\n')

  switch (block.kind) {
    case 'heading1':
    case 'heading2':
    case 'heading3':
    case 'heading4':
    case 'heading5':
    case 'heading6':
      return `${'#'.repeat(Number(block.kind.slice(-1)))} ${text}`
    case 'bullet':
      return lines.map((line, index) => (index === 0 ? `- ${line}` : line)).join('\n')
    case 'numbered':
      return lines.map((line, index) => (index === 0 ? `${numberedAt}. ${line}` : line)).join('\n')
    case 'quote':
      return lines.map((line) => (line === '' ? '>' : `> ${line}`)).join('\n')
    case 'code':
      return text === '' ? '```\n```' : `\`\`\`\n${text}\n\`\`\``
    case 'image':
      return `![${block.alt ?? ''}](${text})`
    default:
      return text
  }
}

const LIST_KINDS = new Set(['bullet', 'numbered'])

// Blocks back into the markdown a reader or a model reads. List items stay on their own lines;
// everything else is set apart by a blank line, and each blank block adds another.
export function toMarkdown(blocks: StoredBlock[]): string {
  let numbered = 0
  const pieces: { block: StoredBlock; index: number; markdown: string }[] = []

  blocks.forEach((block, index) => {
    if (blankBlock(block)) {
      numbered = 0
      return
    }

    numbered = block.kind === 'numbered' ? numbered + 1 : 0
    pieces.push({ block, index, markdown: blockMarkdown(block, numbered) })
  })

  let out = ''

  pieces.forEach((piece, at) => {
    if (at > 0) {
      const previous = pieces[at - 1]!
      const empties = piece.index - previous.index - 1
      const list =
        empties === 0 && LIST_KINDS.has(piece.block.kind) && LIST_KINDS.has(previous.block.kind)

      out += list ? '\n' : '\n\n'
      out += '\n'.repeat(empties)
    }

    out += piece.markdown
  })

  return out
}

export function bareId(id: string): string {
  return id.replace(/^b_/, '').replaceAll('-', '').toLowerCase()
}

// A short handle from each block's stored id, lengthened past 8 characters when two blocks share
// the same prefix. The handle is computed, never stored.
export function blockHandle(id: string, blocks: StoredBlock[]): string {
  const raw = bareId(id)
  const others = blocks.filter((block) => block.id !== id).map((block) => bareId(block.id))
  let length = 8

  while (
    length < raw.length &&
    others.some((other) => other.slice(0, length) === raw.slice(0, length))
  ) {
    length += 1
  }

  return `b:${raw.slice(0, length)}`
}

// The document as the model reads it: markdown with each block's handle in front of it.
export function toHandledMarkdown(blocks: StoredBlock[]): string {
  let numbered = 0

  return blocks
    .map((block) => {
      if (blankBlock(block)) {
        numbered = 0

        return `[${blockHandle(block.id, blocks)}] `
      }

      numbered = block.kind === 'numbered' ? numbered + 1 : 0

      return `[${blockHandle(block.id, blocks)}] ${blockMarkdown(block, numbered)}`
    })
    .join('\n\n')
}

// The blocks a document holds now. An entry the room cannot read is skipped, so one bad block
// never hides the rest of the document.
export function readBlocks(doc: Y.Doc): StoredBlock[] {
  const out: StoredBlock[] = []

  for (const item of doc.getArray(BLOCKS).toArray()) {
    if (!(item instanceof Y.Map)) continue

    const id = item.get('id')
    const kind = item.get('kind')
    const stored = item.get('text')
    const text =
      stored instanceof Y.Text ? stored.toJSON() : typeof stored === 'string' ? stored : null

    if (typeof id !== 'string' || typeof kind !== 'string' || text === null) continue

    const region = item.get('region')
    const owner = item.get('owner')
    const alt = item.get('alt')

    out.push({
      id,
      kind: kind as BlockKind,
      text,
      ...(typeof region === 'string' ? { region } : {}),
      ...(typeof owner === 'string' ? { owner } : {}),
      ...(typeof alt === 'string' ? { alt } : {}),
    })
  }

  return out
}

export function blockMap(block: StoredBlock): Y.Map<unknown> {
  const map = new Y.Map<unknown>()
  const text = new Y.Text()

  text.insert(0, block.text)
  map.set('id', block.id)
  map.set('kind', block.kind)
  map.set('text', text)

  if (block.region !== undefined) map.set('region', block.region)
  if (block.owner !== undefined) map.set('owner', block.owner)
  if (block.alt !== undefined) map.set('alt', block.alt)

  return map
}

// The whole array at once, for a document being made.
export function writeBlocks(doc: Y.Doc, blocks: StoredBlock[]): void {
  doc.transact(() => {
    doc.getArray(BLOCKS).push(blocks.map(blockMap))
  })
}

function tidyBlocks(doc: Y.Doc, origin?: unknown): void {
  const array = doc.getArray(BLOCKS)
  const work: { item: Y.Map<unknown>; text: string; stored: Y.Text | null }[] = []

  for (const item of array.toArray()) {
    if (!(item instanceof Y.Map)) continue

    if (item.get('kind') === 'code') continue

    const stored = item.get('text')
    const text =
      stored instanceof Y.Text ? stored.toJSON() : typeof stored === 'string' ? stored : ''
    const clean = stripAgentMarkers(text)

    if (clean !== text)
      work.push({ item, text: clean, stored: stored instanceof Y.Text ? stored : null })
  }

  if (work.length === 0) return

  doc.transact(() => {
    for (const { item, text, stored } of work) {
      const index = array.toArray().indexOf(item)

      if (index === -1) continue

      if (text.trim() === '') {
        array.delete(index, 1)
        continue
      }

      if (stored !== null) {
        stored.delete(0, stored.length)
        stored.insert(0, text)
      } else {
        item.set('text', text)
      }
    }
  }, origin)
}

export function migrate(doc: Y.Doc, origin?: unknown): void {
  const array = doc.getArray(BLOCKS)

  if (array.length > 0) {
    tidyBlocks(doc, origin)

    return
  }

  const legacy = doc.getText(LEGACY_TEXT).toJSON()

  if (legacy.trim() === '') return

  const blocks = parseMarkdown(legacy)

  doc.transact(() => {
    array.push(blocks.map(blockMap))
    doc.getText(LEGACY_TEXT).delete(0, legacy.length)
  }, origin)
}
