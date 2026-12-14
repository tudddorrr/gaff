import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import type { UserId } from '../src/db/ids.ts'

const data = join(mkdtempSync(join(tmpdir(), 'gaff-address-')), 'missing')
process.env.GAFF_DATA_DIR = data

const { publish } = await import('../src/address.ts')
const { readFile } = await import('node:fs/promises')

test('a first boot publishes its address into the data directory it creates', async () => {
  await publish('http://127.0.0.1:1234', 'user-1' as UserId)

  const text = await readFile(join(data, 'server.url'), 'utf8')
  assert.equal(text, 'http http://127.0.0.1:1234\nuser user-1\n')
})
