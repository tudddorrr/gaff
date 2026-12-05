import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { UpdateMeta } from '../src/history/revisions.ts'
import { revisions } from '../src/history/revisions.ts'

const at = (seconds: number) => new Date(Date.UTC(2026, 0, 1, 0, 0, seconds))

const update = (seq: number, seconds: number, overrides: Partial<UpdateMeta> = {}): UpdateMeta => ({
  seq,
  actorId: 'alex',
  actorKind: 'user',
  runId: null,
  createdAt: at(seconds),
  ...overrides,
})

test('groups one burst into one revision', () => {
  const result = revisions([update(1, 0), update(2, 1), update(3, 30)])

  assert.equal(result.length, 1)
  assert.deepEqual(result[0], {
    from: 1,
    to: 3,
    updates: 3,
    actorId: 'alex',
    actorKind: 'user',
    runId: null,
    startedAt: at(0),
    endedAt: at(30),
  })
})

test('splits on a gap over a minute', () => {
  const result = revisions([update(1, 0), update(2, 61)])

  assert.equal(result.length, 2)
  assert.deepEqual([result[0]?.from, result[0]?.to, result[1]?.from, result[1]?.to], [1, 1, 2, 2])
})

test('splits on actor, on kind, and on run', () => {
  const result = revisions([
    update(1, 0),
    update(2, 1, { actorId: 'sam' }),
    update(3, 2, { actorId: 'sam', actorKind: 'agent', runId: 'r_1' }),
    update(4, 3, { actorId: 'sam', actorKind: 'agent', runId: 'r_1' }),
    update(5, 4, { actorId: 'sam', actorKind: 'agent', runId: 'r_2' }),
  ])

  assert.deepEqual(
    result.map((r) => [r.actorId, r.actorKind, r.runId, r.from, r.to]),
    [
      ['alex', 'user', null, 1, 1],
      ['sam', 'user', null, 2, 2],
      ['sam', 'agent', 'r_1', 3, 4],
      ['sam', 'agent', 'r_2', 5, 5],
    ],
  )
})

test('sorts by sequence', () => {
  const result = revisions([update(3, 2), update(1, 0), update(2, 1)])

  assert.equal(result.length, 1)
  assert.deepEqual([result[0]?.from, result[0]?.to], [1, 3])
})

test('no updates, no revisions', () => {
  assert.deepEqual(revisions([]), [])
})
