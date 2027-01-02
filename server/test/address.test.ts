import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

const data = join(mkdtempSync(join(tmpdir(), 'gaff-address-')), 'missing')
process.env.GAFF_DATA_DIR = data

const { publish } = await import('../src/address.ts')
const { asId } = await import('../src/db/ids.ts')
const { readFile } = await import('node:fs/promises')

void test('a first boot publishes its address into the data directory it creates', async () => {
  const user = asId<'User'>('00000000-0000-4000-8000-000000000001')

  await publish('http://127.0.0.1:1234', user)

  const text = await readFile(join(data, 'server.url'), 'utf8')
  assert.equal(text, `http http://127.0.0.1:1234\nuser ${user}\n`)
})
