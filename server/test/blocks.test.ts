import assert from 'node:assert/strict'
import { test } from 'node:test'
import * as Y from 'yjs'
import type { UserId } from '../src/db/ids.ts'
import {
  blockMap,
  migrate,
  parseMarkdown,
  readBlocks,
  toHandledMarkdown,
  toMarkdown,
} from '../src/sync/blocks.ts'

function ids() {
  let next = 0

  return () => `b${(next += 1)}`
}

test('markdown parses into blocks and back', () => {
  const markdown =
    '# Title\n\nfirst para\nstill first\n\n- one\n- two\n\n> quoted\n\n```\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n![alt](pic.png)'

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['heading1', 'text', 'bullet', 'bullet', 'quote', 'code', 'table', 'image'],
  )
  assert.equal(blocks[1]?.text, 'first para\nstill first')
  assert.equal(blocks[5]?.text, 'code')
  assert.equal(blocks[7]?.alt, 'alt')
  assert.equal(toMarkdown(blocks), markdown)
})

test('headings five and six keep their hashes through blocks', () => {
  const markdown = '##### five\n\n###### six'
  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['heading5', 'heading6'],
  )
  assert.equal(toMarkdown(blocks), markdown)
})

test('an agent region becomes blocks that keep its name', () => {
  const owner = '0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11' as UserId
  const markdown = `intro\n<!-- agent owner:${owner} id:r_1 -->\n# Head\n\nbody\n<!-- /agent -->\n`

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.kind),
    ['text', 'heading1', 'text'],
  )
  assert.equal(blocks[1]?.owner, owner)
  assert.equal(toMarkdown(blocks), 'intro\n\n# Head\n\nbody')
})

test('a document written as text migrates to blocks once', () => {
  const doc = new Y.Doc()

  doc.getText('content').insert(0, '# Title\n\nbody')

  migrate(doc)
  migrate(doc)

  const blocks = readBlocks(doc)

  assert.equal(blocks.length, 2)
  assert.equal(doc.getText('content').toJSON(), '')
  assert.equal(toMarkdown(blocks), '# Title\n\nbody')

  doc.destroy()
})

test('a marker line left in a legacy document never becomes a block', () => {
  const markdown = 'intro\n\nbody\n\n<!-- /agent -->\n'

  const blocks = parseMarkdown(markdown, ids())

  assert.deepEqual(
    blocks.map((block) => block.text),
    ['intro', 'body'],
  )
  assert.ok(!blocks.some((block) => block.text.includes('<!--')))
})

test('an existing block holding a marker line loses it on load', () => {
  const doc = new Y.Doc()
  const array = doc.getArray('blocks')
  const withMarker = new Y.Map<unknown>()
  const markedText = new Y.Text()
  markedText.insert(0, 'first\n<!-- /agent -->\nsecond')
  withMarker.set('id', 'b1')
  withMarker.set('kind', 'text')
  withMarker.set('text', markedText)
  const onlyMarker = new Y.Map<unknown>()
  const markerText = new Y.Text()
  markerText.insert(0, '<!-- /agent -->')
  onlyMarker.set('id', 'b2')
  onlyMarker.set('kind', 'text')
  onlyMarker.set('text', markerText)
  const code = new Y.Map<unknown>()
  const codeText = new Y.Text()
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

test('blank blocks add a blank line to the markdown', () => {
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

test('a blank block holding a newline survives a room load', () => {
  const doc = new Y.Doc()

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
