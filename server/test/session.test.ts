import assert from 'node:assert/strict'
import { test } from 'node:test'
import { checkHeaders, sessionHeaders } from '../src/agent/session.ts'
import { asId } from '../src/db/ids.ts'

const DOCUMENT = asId<'Document'>('0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11')

void test('the OpenCode Go gateway is sent a session named by the document', () => {
  const headers = sessionHeaders('opencode-go', DOCUMENT)

  assert.deepEqual(headers, { 'x-opencode-session': 'ses_0b8f8f1e3a634b399a1e2b0b2b5f0d11' })
})

void test('a check names a session of its own, so the gateway routes it', () => {
  const agent = '6b1a0f4c-9e2d-4f6a-8d3b-1c2d3e4f5a6b'

  assert.deepEqual(checkHeaders('opencode-go', agent), {
    'x-opencode-session': 'ses_6b1a0f4c9e2d4f6a8d3b1c2d3e4f5a6b',
  })
})

void test('no other provider is told about a session', () => {
  for (const provider of ['opencode', 'openai', 'anthropic', '']) {
    assert.deepEqual(sessionHeaders(provider, DOCUMENT), {}, provider)
    assert.deepEqual(checkHeaders(provider, 'any'), {}, provider)
  }
})
