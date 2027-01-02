import type { Doc } from 'yjs'
import { randomUUID } from 'node:crypto'
import { Map as YMap, Text as YText } from 'yjs'

// The Y.Array a document's blocks live in, named the same in crates/gaff/src/sync.rs.
export const BLOCKS = 'blocks'

// The Y.Text documents held before blocks, kept only so an old document migrates once.
export const LEGACY_TEXT = 'content'

const BLOCK_KINDS = [
  'text',
  'heading1',
  'heading2',
  'heading3',
  'heading4',
  'heading5',
  'heading6',
  'bullet',
  'numbered',
  'task',
  'taskChecked',
  'quote',
  'code',
  'table',
  'image',
  'video',
  'divider',
] as const

export type BlockKind = (typeof BLOCK_KINDS)[number]

const BLOCK_KIND_SET = new Set<string>(BLOCK_KINDS)

export function isBlockKind(value: string): value is BlockKind {
  return BLOCK_KIND_SET.has(value)
}

const HEADING_KINDS: Array<BlockKind> = [
  'heading1',
  'heading2',
  'heading3',
  'heading4',
  'heading5',
  'heading6',
]

// Yjs types carry no discriminant, so the prototype is the brand.
export function isMap(value: unknown): value is YMap<unknown> {
  return (
    typeof value === 'object' &&
    value !== null &&
    Object.prototype.isPrototypeOf.call(YMap.prototype, value)
  )
}

export function isText(value: unknown): value is YText {
  return (
    typeof value === 'object' &&
    value !== null &&
    Object.prototype.isPrototypeOf.call(YText.prototype, value)
  )
}

export type StoredBlock = {
  id: string
  kind: BlockKind
  text: string
  // The depth of a list item; absent means the top level.
  depth?: number
  // The fence's code language, as written in markdown.
  codeLanguage?: string
  // The title a code block carries, written on its fence line after the code language.
  title?: string
  // The agent region a block written by a run belongs to, and who owns it.
  region?: string
  owner?: string
  alt?: string
  // A photo's width as a share of the text column; absent means fit the column.
  width?: number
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

  if (kept.length === lines.length) {
    return text
  }

  return kept.join('\n').replaceAll(/^\n+|\n+$/g, '')
}
const HEADING = /^(#{1,6})\s+(.*?)\s*$/
const HEADING_EMPTY = /^(#{1,6})\s*$/
const BULLET = /^[-*+]\s+(.*)$/
const NUMBERED = /^\d+\.\s+(.*)$/
const TASK = /^[-*+]\s+\[([ xX])\](?:\s+(.*))?$/
const QUOTE = /^>\s?(.*)$/
const IMAGE = /^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)\s*$/
const VIDEO = /^https?:\/\/(?:www\.)?(?:youtube\.com|youtu\.be|vimeo\.com)\/\S+$/
const TABLE_HEAD = /^\|.*\|\s*$/
const TABLE_RULE = /^\|?[\s:|-]+\|?$/
const DIVIDER = /^\s*---\s*$/
const PLAIN_TAGS = new Set([
  'plain',
  'text',
  'txt',
  'plaintext',
  'log',
  'csv',
  'tsv',
  'raw',
  'none',
  'output',
  'ansi',
])

function tableStart(lines: Array<string>, at: number): boolean {
  return (
    TABLE_HEAD.test(lines[at] ?? '') &&
    at + 1 < lines.length &&
    TABLE_RULE.test(lines[at + 1] ?? '')
  )
}

export function newBlockId(): string {
  return `b_${randomUUID()}`
}

function startsBlock(line: string): boolean {
  const list = line.trimStart()

  return (
    AGENT_OPEN.test(line.trim()) ||
    line.startsWith('```') ||
    HEADING.test(line) ||
    HEADING_EMPTY.test(line) ||
    TASK.test(list) ||
    BULLET.test(list) ||
    NUMBERED.test(list) ||
    QUOTE.test(line) ||
    IMAGE.test(line) ||
    VIDEO.test(line) ||
    DIVIDER.test(line)
  )
}

function listIndent(line: string): number {
  let width = 0

  for (const ch of line) {
    if (ch === ' ') {
      width += 1
    } else if (ch === '\t') {
      width += 2
    } else {
      break
    }
  }

  return width
}

// One indent step of 2, 3 or 4 spaces, or a tab, nests one level deeper. A shallower indent
// returns to the level it matches, so a document using 4 spaces per level reads the same way.
function listDepth(stack: Array<number>, line: string): number {
  const indent = listIndent(line)
  const first = stack[0]

  if (first === undefined) {
    stack.push(indent)
    return 0
  }

  if (indent < first) {
    stack[0] = indent
  }

  while (stack.length > 1) {
    const top = stack.at(-1)

    if (top === undefined || indent >= top) {
      break
    }

    stack.pop()
  }

  const top = stack.at(-1)

  if (top !== undefined && indent > top) {
    stack.push(indent)
  }

  return Math.min(stack.length - 1, 8)
}

// Markdown into blocks. A blank line separates blocks and is not kept: the client puts the air
// between blocks back when it draws them.
export function parseMarkdown(
  markdown: string,
  makeId: () => string = newBlockId,
  mark?: RegionMark,
): Array<StoredBlock> {
  const lines = markdown.split('\n')
  const lineAt = (index: number) => lines[index] ?? ''
  const out: Array<StoredBlock> = []
  const listStack: Array<number> = []
  let at = 0

  const push = (kind: BlockKind, text: string, extra?: Partial<StoredBlock>) => {
    out.push({
      id: makeId(),
      kind,
      text,
      ...(mark === undefined ? null : { region: mark.region, owner: mark.owner }),
      ...extra,
    })
  }
  const pushed = () => {
    listStack.length = 0
  }

  while (at < lines.length) {
    const line = lineAt(at)

    if (line.trim() === '') {
      at += 1
      continue
    }

    const region = AGENT_OPEN.exec(line.trim())

    if (region !== null) {
      pushed()
      const body: Array<string> = []

      at += 1
      while (at < lines.length && lineAt(at).trim() !== AGENT_CLOSE) {
        body.push(lineAt(at))
        at += 1
      }
      at += 1

      const [, owner = '', id = ''] = region

      out.push(...parseMarkdown(body.join('\n'), makeId, { region: id, owner }))
      pushed()
      continue
    }

    // A closing marker with no opening marker in front of it is no words of the document.
    if (line.trim() === AGENT_CLOSE) {
      pushed()
      at += 1
      continue
    }

    if (line.startsWith('```')) {
      pushed()
      const raw = line.slice(3).trim()
      const gap = raw.search(/\s/)
      const word = gap === -1 ? raw : raw.slice(0, gap)
      const codeLanguage = word === '' || PLAIN_TAGS.has(word.toLowerCase()) ? undefined : word
      const title = gap === -1 ? '' : raw.slice(gap + 1).trim()
      const body: Array<string> = []

      at += 1
      while (at < lines.length && !lineAt(at).startsWith('```')) {
        body.push(lineAt(at))
        at += 1
      }
      at += 1

      const extra: Partial<StoredBlock> = {}

      if (codeLanguage !== undefined) {
        extra.codeLanguage = codeLanguage
      }
      if (title !== '') {
        extra.title = title
      }
      push('code', body.join('\n'), Object.keys(extra).length === 0 ? undefined : extra)
      continue
    }

    const heading = HEADING.exec(line) ?? HEADING_EMPTY.exec(line)

    if (heading !== null) {
      pushed()
      const level = heading[1]?.length ?? 1

      push(HEADING_KINDS[level - 1] ?? 'text', heading[2] ?? '')
      at += 1
      continue
    }

    const image = IMAGE.exec(line)

    if (image !== null) {
      pushed()
      push('image', image[2] ?? '', { alt: image[1] ?? '' })
      at += 1
      continue
    }

    if (VIDEO.test(line.trim())) {
      pushed()
      push('video', line.trim())
      at += 1
      continue
    }

    if (tableStart(lines, at)) {
      pushed()
      const body: Array<string> = []

      while (at < lines.length && TABLE_HEAD.test(lineAt(at))) {
        body.push(lineAt(at))
        at += 1
      }

      push('table', body.join('\n'))
      continue
    }

    if (DIVIDER.test(line)) {
      pushed()
      push('divider', '')
      at += 1
      continue
    }

    if (QUOTE.test(line)) {
      pushed()
      const body: Array<string> = []

      while (at < lines.length) {
        const quoted = QUOTE.exec(lineAt(at))

        if (quoted === null) {
          break
        }

        body.push(quoted[1] ?? '')
        at += 1
      }

      push('quote', body.join('\n'))
      continue
    }

    const listLine = line.trimStart()
    const task = TASK.exec(listLine)

    if (task !== null) {
      const depth = listDepth(listStack, line)

      push(
        task[1] === ' ' ? 'task' : 'taskChecked',
        task[2] ?? '',
        depth > 0 ? { depth } : undefined,
      )
      at += 1
      continue
    }

    const bullet = BULLET.exec(listLine)

    if (bullet !== null) {
      const depth = listDepth(listStack, line)

      push('bullet', bullet[1] ?? '', depth > 0 ? { depth } : undefined)
      at += 1
      continue
    }

    const numbered = NUMBERED.exec(listLine)

    if (numbered !== null) {
      const depth = listDepth(listStack, line)

      push('numbered', numbered[1] ?? '', depth > 0 ? { depth } : undefined)
      at += 1
      continue
    }

    pushed()

    const body: Array<string> = []

    while (
      at < lines.length &&
      lineAt(at).trim() !== '' &&
      !startsBlock(lineAt(at)) &&
      !isAgentMarker(lineAt(at)) &&
      !tableStart(lines, at)
    ) {
      body.push(lineAt(at))
      at += 1
    }

    push('text', body.join('\n'))
  }

  return out
}

function listIndentText(depth: number | undefined): string {
  return '  '.repeat(Math.max(0, Math.min(depth ?? 0, 8)))
}

function blankBlock(block: StoredBlock): boolean {
  const text = block.kind === 'code' ? block.text : stripAgentMarkers(block.text)
  const codeWithMeta =
    block.kind === 'code' && ((block.codeLanguage ?? '') !== '' || (block.title ?? '') !== '')

  return (
    text.trim() === '' &&
    block.kind !== 'image' &&
    block.kind !== 'video' &&
    block.kind !== 'divider' &&
    !codeWithMeta
  )
}

function blockMarkdown(block: StoredBlock, numberedAt: number): string {
  if (blankBlock(block)) {
    return ''
  }

  const text = block.kind === 'code' ? block.text : stripAgentMarkers(block.text)
  const lines = text.split('\n')
  const indent = listIndentText(block.depth)

  switch (block.kind) {
    case 'heading1':
    case 'heading2':
    case 'heading3':
    case 'heading4':
    case 'heading5':
    case 'heading6':
      return `${'#'.repeat(Number(block.kind.slice(-1)))} ${text}`
    case 'bullet':
      return lines.map((line, index) => (index === 0 ? `${indent}- ${line}` : line)).join('\n')
    case 'numbered':
      return lines
        .map((line, index) => (index === 0 ? `${indent}${numberedAt}. ${line}` : line))
        .join('\n')
    case 'task':
      return lines.map((line, index) => (index === 0 ? `${indent}- [ ] ${line}` : line)).join('\n')
    case 'taskChecked':
      return lines.map((line, index) => (index === 0 ? `${indent}- [x] ${line}` : line)).join('\n')
    case 'quote':
      return lines.map((line) => (line === '' ? '>' : `> ${line}`)).join('\n')
    case 'code': {
      const title = block.title?.trim() ?? ''
      const codeLanguage = block.codeLanguage ?? (title === '' ? '' : 'text')
      const info = [codeLanguage, title].filter((word) => word !== '').join(' ')
      const fence = `\`\`\`${info}`

      return text === '' ? `${fence}\n\`\`\`` : `${fence}\n${text}\n\`\`\``
    }
    case 'image':
      return `![${block.alt ?? ''}](${text})`
    case 'divider':
      return '---'
    default:
      return text
  }
}

const LIST_KINDS = new Set(['bullet', 'numbered', 'task', 'taskChecked'])

// The number each ordered item takes, counted per nesting level and restarted when a shallower
// item or another kind interrupts its level.
function listNumbers(blocks: Array<StoredBlock>): Array<number> {
  const counters = new Array<number>(9).fill(0)

  return blocks.map((block) => {
    if (blankBlock(block) || !LIST_KINDS.has(block.kind)) {
      counters.fill(0)
      return 0
    }

    const depth = Math.max(0, Math.min(block.depth ?? 0, 8))

    for (let level = depth + 1; level <= 8; level += 1) {
      counters[level] = 0
    }

    if (block.kind === 'numbered') {
      counters[depth] = (counters[depth] ?? 0) + 1
      return counters[depth]
    }

    counters[depth] = 0
    return 0
  })
}

// Blocks back into the markdown a reader or a model reads. List items stay on their own lines;
// everything else is set apart by a blank line, and each blank block adds another.
export function toMarkdown(blocks: Array<StoredBlock>): string {
  const numbers = listNumbers(blocks)
  const pieces: Array<{ block: StoredBlock; index: number; markdown: string }> = []

  blocks.forEach((block, index) => {
    if (blankBlock(block)) {
      return
    }

    pieces.push({ block, index, markdown: blockMarkdown(block, numbers[index] ?? 0) })
  })

  let out = ''
  let previous: { block: StoredBlock; index: number; markdown: string } | undefined

  for (const piece of pieces) {
    if (previous !== undefined) {
      const empties = piece.index - previous.index - 1
      const list =
        empties === 0 && LIST_KINDS.has(piece.block.kind) && LIST_KINDS.has(previous.block.kind)

      out += list ? '\n' : '\n\n'
      out += '\n'.repeat(empties)
    }

    out += piece.markdown
    previous = piece
  }

  return out
}

export function bareId(id: string): string {
  return id.replace(/^b_/, '').replaceAll('-', '').toLowerCase()
}

// A short handle from each block's stored id, lengthened past 8 characters when two blocks share
// the same prefix. The handle is computed, never stored.
export function blockHandle(id: string, blocks: Array<StoredBlock>): string {
  const raw = bareId(id)
  const others = blocks
    .values()
    .filter((block) => block.id !== id)
    .map((block) => bareId(block.id))
    .toArray()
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
export function toHandledMarkdown(blocks: Array<StoredBlock>): string {
  const numbers = listNumbers(blocks)

  return blocks
    .map((block, index) => {
      const handle = blockHandle(block.id, blocks)

      if (blankBlock(block)) {
        return `[${handle}] `
      }

      return `[${handle}] ${blockMarkdown(block, numbers[index] ?? 0)}`
    })
    .join('\n\n')
}

// The blocks a document holds now. An entry the room cannot read is skipped, so one bad block
// never hides the rest of the document.
export function readBlocks(doc: Doc): Array<StoredBlock> {
  const out: Array<StoredBlock> = []

  for (const item of doc.getArray(BLOCKS).toArray()) {
    if (!isMap(item)) {
      continue
    }

    const id = item.get('id')
    const kind = item.get('kind')
    const stored = item.get('text')
    const text = isText(stored) ? stored.toJSON() : typeof stored === 'string' ? stored : null

    if (typeof id !== 'string' || typeof kind !== 'string' || !isBlockKind(kind) || text === null) {
      continue
    }

    const region = item.get('region')
    const owner = item.get('owner')
    const alt = item.get('alt')
    const width = item.get('width')
    const depth = item.get('depth')
    const codeLanguage = item.get('codeLanguage')
    const title = item.get('title')

    out.push({
      id,
      kind,
      text,
      ...(typeof depth === 'number' && depth > 0
        ? { depth: Math.min(Math.floor(depth), 8) }
        : null),
      ...(typeof codeLanguage === 'string' && codeLanguage !== '' ? { codeLanguage } : null),
      ...(typeof title === 'string' && title !== '' ? { title } : null),
      ...(typeof region === 'string' ? { region } : null),
      ...(typeof owner === 'string' ? { owner } : null),
      ...(typeof alt === 'string' ? { alt } : null),
      ...(typeof width === 'number' ? { width: Math.max(0.25, Math.min(1, width)) } : null),
    })
  }

  return out
}

export function blockMap(block: StoredBlock): YMap<unknown> {
  const map = new YMap<unknown>()
  const text = new YText()

  text.insert(0, block.text)
  map.set('id', block.id)
  map.set('kind', block.kind)
  map.set('text', text)

  if (block.depth !== undefined && block.depth > 0) {
    map.set('depth', Math.min(block.depth, 8))
  }
  if (block.codeLanguage !== undefined) {
    map.set('codeLanguage', block.codeLanguage)
  }
  if (block.title !== undefined) {
    map.set('title', block.title)
  }
  if (block.region !== undefined) {
    map.set('region', block.region)
  }
  if (block.owner !== undefined) {
    map.set('owner', block.owner)
  }
  if (block.alt !== undefined) {
    map.set('alt', block.alt)
  }
  if (block.width !== undefined) {
    map.set('width', Math.max(0.25, Math.min(1, block.width)))
  }

  return map
}

// The whole array at once, for a document being made.
export function writeBlocks(doc: Doc, blocks: Array<StoredBlock>): void {
  doc.transact(() => {
    doc.getArray(BLOCKS).push(blocks.map(blockMap))
  })
}

function tidyBlocks(doc: Doc, origin?: unknown): void {
  const array = doc.getArray(BLOCKS)
  const work: Array<{ item: YMap<unknown>; text: string; stored: YText | null }> = []

  for (const item of array.toArray()) {
    if (!isMap(item)) {
      continue
    }

    if (item.get('kind') === 'code' || item.get('kind') === 'divider') {
      continue
    }

    const stored = item.get('text')
    const text = isText(stored) ? stored.toJSON() : typeof stored === 'string' ? stored : ''
    const clean = stripAgentMarkers(text)

    if (clean !== text) {
      work.push({ item, text: clean, stored: isText(stored) ? stored : null })
    }
  }

  if (work.length === 0) {
    return
  }

  doc.transact(() => {
    for (const { item, text, stored } of work) {
      const index = array.toArray().indexOf(item)

      if (index === -1) {
        continue
      }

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

export function migrate(doc: Doc, origin?: unknown): void {
  const array = doc.getArray(BLOCKS)

  if (array.length > 0) {
    tidyBlocks(doc, origin)

    return
  }

  const legacy = doc.getText(LEGACY_TEXT).toJSON()

  if (legacy.trim() === '') {
    return
  }

  const blocks = parseMarkdown(legacy)

  doc.transact(() => {
    array.push(blocks.map(blockMap))
    doc.getText(LEGACY_TEXT).delete(0, legacy.length)
  }, origin)
}
