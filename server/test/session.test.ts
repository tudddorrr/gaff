import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { DocumentId } from '../src/db/ids.ts'
import { sessionHeaders } from '../src/agent/session.ts'

const DOCUMENT = '0b8f8f1e-3a63-4b39-9a1e-2b0b2b5f0d11' as DocumentId

test('the console gateway is sent a session named by the document', () => {
  const headers = sessionHeaders('https://opencode.ai/inference/go/openai/v1', DOCUMENT)

  assert.deepEqual(headers, { 'x-opencode-session': 'ses_0b8f8f1e3a634b399a1e2b0b2b5f0d11' })
})

test('any other endpoint is told nothing about a session', () => {
  for (const baseUrl of [
    'https://api.openai.com/v1',
    'https://opencode.ai.example.com/v1',
    'http://127.0.0.1:8080/v1',
    'not a url',
  ]) {
    assert.deepEqual(sessionHeaders(baseUrl, DOCUMENT), {}, baseUrl)
  }
})
