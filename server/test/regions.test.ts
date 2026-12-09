import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { UserId } from '../src/db/ids.ts'
import { block, find } from '../src/agent/regions.ts'

const OWNER = '0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11' as UserId

function one(id: string, body: string) {
  return block({ owner: OWNER, id }, body)
}

test('a block opens with a marker naming its owner and id, and closes on its own line', () => {
  assert.equal(
    one('r_1', '# Title\n\nbody'),
    `<!-- agent owner:${OWNER} id:r_1 -->\n# Title\n\nbody\n<!-- /agent -->\n`,
  )
})

test('a region is found by its id, and its body holds no marker', () => {
  const text = `intro\n${one('r_1', 'first')}\nmiddle\n${one('r_2', 'second')}end\n`
  const second = find(text, 'r_2')

  assert.ok(second)
  assert.equal(second.body, 'second\n')
  assert.equal(text.slice(second.start, second.end), one('r_2', 'second'))

  const first = find(text, 'r_1')

  assert.ok(first)
  assert.equal(first.body, 'first\n')
})

test('an unknown id, a missing close, and a look-alike id find nothing', () => {
  assert.equal(find(`text\n${one('r_1', 'a')}`, 'r_9'), null)
  assert.equal(find('text\n<!-- agent owner:u id:r_1 -->\nbody\n', 'r_1'), null)
  assert.equal(find(`text\n${one('r_1', 'a')}`, 'r_'), null)
  assert.equal(find('plain text', 'r_1'), null)
})
