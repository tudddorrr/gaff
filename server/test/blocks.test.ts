import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Doc, Map as YMap, Text as YText } from 'yjs'
import { regionBlocks } from '../src/agent/tools/edit.ts'
import { asId } from '../src/db/ids.ts'
import {
  blockMap,
  migrate,
  parseMarkdown,
  readBlocks,
  toHandledMarkdown,
  toMarkdown,
  writeBlocks,
} from '../src/sync/blocks.ts'

function ids() {
  let next = 0

  return () => `b${(next += 1)}`
}

void test('markdown parses into blocks and back', () => {
  const markdown =
    '# Title\n\nfirst para\nstill first\n\n- one\n- two\n\n> quoted\n\n```\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![alt](pic.png)'

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['heading1', 'text', 'bullet', 'bullet', 'quote', 'code', 'table', 'image'],
  )
  assert.equal(blocks[1]?.text, 'first para\nstill first')
  assert.equal(blocks[5]?.text, 'code')
  assert.equal(blocks[5]?.codeLanguage, undefined)
  assert.equal(blocks[7]?.alt, 'alt')
  assert.equal(toMarkdown(blocks), markdown)
})

void test('a photo width travels through blocks and stays within the column', () => {
  const doc = new Doc()

  writeBlocks(doc, [
    { id: 'b1', kind: 'image', text: '/files/one.png', alt: 'one', width: 0.6 },
    { id: 'b2', kind: 'image', text: '/files/two.png', alt: 'two', width: 0.1 },
  ])

  const read = readBlocks(doc)

  assert.equal(read[0]?.width, 0.6)
  assert.equal(read[1]?.width, 0.25)
  assert.equal(toMarkdown(read), '![one](/files/one.png)\n\n![two](/files/two.png)')
  doc.destroy()
})

void test('a code fence code language parses and travels through blocks and markdown', () => {
  const markdown = '```js\nconst x = 1\n```\n\n```\nplain\n```'
  const blocks = parseMarkdown(markdown, ids())

  assert.equal(blocks[0]?.codeLanguage, 'js')
  assert.equal(blocks[1]?.codeLanguage, undefined)
  assert.equal(toMarkdown(blocks), markdown)

  const doc = new Doc()
  writeBlocks(doc, blocks)

  assert.equal(readBlocks(doc)[0]?.codeLanguage, 'js')
  assert.equal(readBlocks(doc)[1]?.codeLanguage, undefined)
  doc.destroy()
})

void test('a code fence title follows its code language and round-trips', () => {
  const markdown =
    '```javascript documents.js\nconst x = 1\n```\n\n```text notes.txt\nplain words\n```'
  const blocks = parseMarkdown(markdown, ids())

  assert.equal(blocks[0]?.codeLanguage, 'javascript')
  assert.equal(blocks[0]?.title, 'documents.js')
  assert.equal(blocks[1]?.codeLanguage, undefined)
  assert.equal(blocks[1]?.title, 'notes.txt')
  assert.equal(toMarkdown(blocks), markdown)

  const doc = new Doc()
  writeBlocks(doc, blocks)

  assert.equal(readBlocks(doc)[0]?.title, 'documents.js')
  assert.equal(readBlocks(doc)[1]?.title, 'notes.txt')
  doc.destroy()
})

void test('an empty code fence with a code language or title survives markdown', () => {
  const markdown = '```javascript documents.js\n```\n\n```text notes.txt\n```'
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => [block.kind, block.codeLanguage, block.title]),
    [
      ['code', 'javascript', 'documents.js'],
      ['code', undefined, 'notes.txt'],
    ],
  )
  assert.equal(toMarkdown(blocks), markdown)
  assert.match(toHandledMarkdown(blocks), /documents\.js/)
})

void test('a table directly under a paragraph still becomes its own block', () => {
  const markdown = 'intro\n\n| a | b |\n|:---|---:|\n| 1 | 2 |'
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['text', 'table'],
  )
  assert.equal(blocks[1]?.text, '| a | b |\n|:---|---:|\n| 1 | 2 |')
  assert.equal(toMarkdown(blocks), markdown)

  const tight = 'intro\n| a | b |\n|---|---|\n| 1 | 2 |'
  const next = parseMarkdown(tight, ids())

  assert.deepEqual(
    next.map((block) => block.kind),
    ['text', 'table'],
  )
})

void test('a divider parses and round-trips on its own line', () => {
  const markdown = 'intro\n\n---\n\noutro'
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['text', 'divider', 'text'],
  )
  assert.equal(blocks[1]?.text, '')
  assert.equal(toMarkdown(blocks), markdown)
  assert.match(toHandledMarkdown(blocks), /\] ---$/m)
})

void test('a divider block with no words survives a migration', () => {
  const doc = new Doc()

  writeBlocks(doc, [
    { id: 'b1', kind: 'divider', text: '' },
    { id: 'b2', kind: 'text', text: 'after' },
  ])
  migrate(doc)

  assert.deepEqual(
    readBlocks(doc).map((block) => block.kind),
    ['divider', 'text'],
  )
  assert.equal(toMarkdown(readBlocks(doc)), '---\n\nafter')

  doc.destroy()
})

void test('headings five and six keep their hashes through blocks', () => {
  const markdown = '##### five\n\n###### six'
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['heading5', 'heading6'],
  )
  assert.equal(toMarkdown(blocks), markdown)
})

void test('a block marker in text an agent writes stays words', () => {
  const owner = asId<'User'>('0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11')
  const blocks = regionBlocks(
    'intro\n<!-- agent owner:someone id:r_other -->\nbody\n<!-- /agent -->',
    'r_mine',
    owner,
  )

  assert.ok(blocks.every((block) => block.region === 'r_mine' && block.owner === owner))
  assert.ok(!blocks.some((block) => block.region === 'r_other'))
})

void test('an agent region becomes blocks that keep its name', () => {
  const owner = asId<'User'>('0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11')
  const markdown = `intro\n<!-- agent owner:${owner} id:r_1 -->\n# Head\n\nbody\n<!-- /agent -->\n`

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['text', 'heading1', 'text'],
  )
  assert.equal(blocks[1]?.owner, owner)
  assert.equal(toMarkdown(blocks), 'intro\n\n# Head\n\nbody')
})

void test('nested lists and tasks keep their depth through markdown', () => {
  const markdown = [
    '- top',
    '  - child',
    '    - deep',
    '1. one',
    '  1. nested one',
    '  2. nested two',
    '2. two',
    '- [x] done',
    '- [ ] open',
  ].join('\n')

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => [block.kind, block.text, block.depth ?? 0]),
    [
      ['bullet', 'top', 0],
      ['bullet', 'child', 1],
      ['bullet', 'deep', 2],
      ['numbered', 'one', 0],
      ['numbered', 'nested one', 1],
      ['numbered', 'nested two', 1],
      ['numbered', 'two', 0],
      ['taskChecked', 'done', 0],
      ['task', 'open', 0],
    ],
  )
  assert.equal(
    toMarkdown(blocks),
    [
      '- top',
      '  - child',
      '    - deep',
      '1. one',
      '  1. nested one',
      '  2. nested two',
      '2. two',
      '- [x] done',
      '- [ ] open',
    ].join('\n'),
  )
})

void test('four-space and tab indents parse as nesting too', () => {
  const markdown = ['- top', '    - four', '\t- tab', '  - two'].join('\n')
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => [block.text, block.depth ?? 0]),
    [
      ['top', 0],
      ['four', 1],
      ['tab', 1],
      ['two', 1],
    ],
  )
})

void test('a list indented at the start and outdented later keeps the new baseline', () => {
  const markdown = ['  - top', '- next', '  - child'].join('\n')
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => [block.text, block.depth ?? 0]),
    [
      ['top', 0],
      ['next', 0],
      ['child', 1],
    ],
  )
})

void test('a stored block writes its depth to the room and reads it back', () => {
  const doc = new Doc()
  writeBlocks(doc, [
    { id: 'b1', kind: 'bullet', text: 'child', depth: 2 },
    { id: 'b2', kind: 'task', text: 'open' },
  ])

  assert.deepEqual(readBlocks(doc), [
    { id: 'b1', kind: 'bullet', text: 'child', depth: 2 },
    { id: 'b2', kind: 'task', text: 'open' },
  ])

  doc.destroy()
})

void test('a document written as text migrates to blocks once', () => {
  const doc = new Doc()

  doc.getText('content').insert(0, '# Title\n\nbody')

  migrate(doc)
  migrate(doc)

  const blocks = readBlocks(doc)

  assert.equal(blocks.length, 2)
  assert.equal(doc.getText('content').toJSON(), '')
  assert.equal(toMarkdown(blocks), '# Title\n\nbody')

  doc.destroy()
})

void test('a marker line left in a legacy document never becomes a block', () => {
  const markdown = 'intro\n\nbody\n\n<!-- /agent -->\n'

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.text),
    ['intro', 'body'],
  )
  assert.ok(!blocks.some((block) => block.text.includes('<!--')))
})

void test('an existing block holding a marker line loses it on load', () => {
  const doc = new Doc()
  const array = doc.getArray('blocks')
  const withMarker = new YMap<unknown>()
  const markedText = new YText()
  markedText.insert(0, 'first\n<!-- /agent -->\nsecond')
  withMarker.set('id', 'b1')
  withMarker.set('kind', 'text')
  withMarker.set('text', markedText)
  const onlyMarker = new YMap<unknown>()
  const markerText = new YText()
  markerText.insert(0, '<!-- /agent -->')
  onlyMarker.set('id', 'b2')
  onlyMarker.set('kind', 'text')
  onlyMarker.set('text', markerText)
  const code = new YMap<unknown>()
  const codeText = new YText()
  codeText.insert(0, '<!-- /agent -->')
  code.set('id', 'b3')
  code.set('kind', 'code')
  code.set('text', codeText)
  array.push([withMarker, onlyMarker, code])

  migrate(doc)

  const blocks = readBlocks(doc)

  assert.deepEqual(
    blocks.map((block) => [block.id, block.kind, block.text]),
    [
      ['b1', 'text', 'first\nsecond'],
      ['b3', 'code', '<!-- /agent -->'],
    ],
  )

  doc.destroy()
})

void test('blank blocks add a blank line to the markdown', () => {
  const blocks = [
    { id: 'b1', kind: 'text' as const, text: 'one' },
    { id: 'b2', kind: 'text' as const, text: '' },
    { id: 'b3', kind: 'text' as const, text: '' },
    { id: 'b4', kind: 'text' as const, text: 'two' },
    { id: 'b5', kind: 'text' as const, text: '' },
  ]

  assert.equal(toMarkdown(blocks), 'one\n\n\n\ntwo')

  const numbered = [
    { id: 'b1', kind: 'numbered' as const, text: 'one' },
    { id: 'b2', kind: 'numbered' as const, text: '' },
    { id: 'b3', kind: 'numbered' as const, text: 'three' },
  ]
  const handled = toHandledMarkdown(numbered)

  assert.match(handled, /1\. three$/)
  assert.doesNotMatch(handled, /3\. three/)
})

void test('a blank block holding a newline survives a room load', () => {
  const doc = new Doc()

  doc
    .getArray('blocks')
    .push([
      blockMap({ id: 'b1', kind: 'text', text: 'a' }),
      blockMap({ id: 'b2', kind: 'text', text: '\n' }),
      blockMap({ id: 'b3', kind: 'text', text: 'b' }),
    ])

  migrate(doc)

  assert.deepEqual(
    readBlocks(doc).map((block) => block.text),
    ['a', '\n', 'b'],
  )

  doc.destroy()
})
