import type { AddressInfo } from 'node:net'
import { HocuspocusProvider } from '@hocuspocus/provider'
import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import * as Y from 'yjs'
import type { DocumentId, UserId } from '../src/db/ids.ts'
import { call, completion } from './stub-model.ts'
import { client, PATIENCE_MS, sleep, WAIT_MS, waitFor } from './support.ts'

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-agent-'))
process.env.GAFF_PORT = '0'

const { CHAT } = await import('../src/agent/chat.ts')
const { LOCKS, claimsOf, lockBlocks, unlockBlocks } = await import('../src/agent/locks.ts')
const { BLOCKS, blockMap, newBlockId, readBlocks, toMarkdown } =
  await import('../src/sync/blocks.ts')
const { token } = await import('../src/sync/token.ts')
const { AgentEditSource } = await import('../src/db/entities/AgentEditSource.ts')
const { DocumentUpdate } = await import('../src/db/entities/DocumentUpdate.ts')

const MODEL = 'stub'
const API_KEY = 'sk-stub'
const ASK = 'Add a block from the ticket'

type Body = Record<string, unknown>
type Plan = (body: Body) => Body | Promise<Body>

const script: Plan[] = []
const asked: Body[] = []
const headers: Record<string, string | string[] | undefined>[] = []

// An OpenAI-compatible endpoint, so the run is exercised as it ships and only the model is a stub.
const model = createServer((request, response) => {
  let raw = ''

  request.on('data', (chunk) => {
    raw += String(chunk)
  })
  request.on('end', async () => {
    const body = raw === '' ? {} : (JSON.parse(raw) as Body)
    const next = script.shift()

    asked.push(body)
    headers.push(request.headers)
    response.setHeader('content-type', 'application/json')
    response.end(JSON.stringify(next === undefined ? said('no script left') : await next(body)))
  })
})

await new Promise<void>((resolve) => model.listen(0, '127.0.0.1', resolve))

const base = `http://127.0.0.1:${(model.address() as AddressInfo).port}/v1`

// A device calls the one gateway its agent is under. The stub stands in for it, so the run is
// exercised as it ships and only the gateway is the test's.
process.env.GAFF_MODEL_API = base

const { start } = await import('../src/boot.ts')

type App = Awaited<ReturnType<typeof start>>

const app: App = await start()

after(async () => {
  model.close()
  await app.stop()
})

const send = (path: string, method: string, body?: unknown) => client(app)(method, path, body)

function said(content: string): Body {
  return completion({ role: 'assistant', content })
}

function called(name: string, args: object): Body {
  return completion(call('call_1', name, args))
}

// One agent per test: a run answers with the first one, so the agent before it goes.
async function setup(overrides: Body = {}) {
  const held = (await send('/agents', 'GET')).body.agents as { id: string }[]

  for (const agent of held) {
    await send(`/agents/${agent.id}`, 'DELETE')
  }

  const made = await send('/agents', 'POST', {
    provider: 'opencode-go',
    name: 'You',
    instructions: 'Be brief.',
    model: MODEL,
    key: API_KEY,
    ...overrides,
  })

  assert.equal(made.status, 201)

  return made.body
}

async function document(title: string): Promise<DocumentId> {
  const made = await send('/documents', 'POST', { title })

  assert.equal(made.status, 201)

  return (made.body.document as { id: DocumentId }).id
}

async function ask(documentId: DocumentId, text: string) {
  return send(`/documents/${documentId}/messages`, 'POST', { text })
}

// The log is the only store, so a fresh document over it is what a second machine would see.
async function replayed(documentId: DocumentId) {
  const rows = await app.orm.em
    .fork()
    .find(DocumentUpdate, { document: documentId }, { orderBy: { seq: 'asc' } })
  const doc = new Y.Doc()

  for (const row of rows) {
    Y.applyUpdate(doc, new Uint8Array(row.payload))
  }

  return {
    text: toMarkdown(readBlocks(doc)),
    blocks: readBlocks(doc),
    chat: doc
      .getArray<string>(CHAT)
      .toArray()
      .map((entry) => JSON.parse(entry)),
    locks: doc.getMap<string>(LOCKS).get('run') ?? null,
    rows,
  }
}

function regionIn(blocks: { region?: string }[]): string {
  const found = blocks.find((block) => block.region !== undefined)

  assert.ok(found, 'no agent block in the document')

  return found.region as string
}

test('a message and its answers land in the room, and the block refreshes in place', async () => {
  await setup()
  const documentId = await document('Ticket notes')

  script.push(
    () =>
      called('edit_document', {
        edits: [{ op: 'insert', markdown: '# From the ticket\n\nfirst body' }],
      }),
    (body) => {
      const found = /wrote region r_[\w-]+ blocks (b:[0-9a-f]+) (b:[0-9a-f]+)/.exec(
        JSON.stringify(body),
      )

      assert.ok(found, 'the model is told the handles of the blocks it just wrote')

      return called('edit_document', {
        edits: [
          { op: 'replace', block: found[1], markdown: '# From the ticket\n\nsecond body' },
          { op: 'delete', from: found[2] },
        ],
      })
    },
    () => said('I wrote the block.'),
  )

  const sent = await ask(documentId, ASK)

  assert.equal(sent.status, 202)
  assert.deepEqual(sent.body.message, { authorId: app.owner, agent: false, text: ASK })

  await waitFor('the reply in the chat', async () => {
    const { chat } = await replayed(documentId)

    return chat.length === 2 && chat[1].agent === true
  })

  const { text, blocks, chat, locks, rows } = await replayed(documentId)

  assert.equal(text, '# From the ticket\n\nsecond body')
  assert.doesNotMatch(text, /first body/)
  assert.equal(blocks.filter((block) => block.region !== undefined).length, 2)
  assert.equal(new Set(blocks.map((block) => block.region)).size, 1)
  assert.deepEqual(
    chat.map((entry) => [entry.agent, entry.text]),
    [
      [false, ASK],
      [true, 'I wrote the block.'],
    ],
  )
  assert.equal(locks, null)
  // OpenCode Go routes a conversation by its session, so the run sends one for the document.
  assert.equal(headers[0]?.['x-opencode-session'], `ses_${documentId.replaceAll('-', '')}`)
  assert.ok(rows.some((row) => row.actorKind === 'agent' && row.runId !== null))
  assert.ok(rows.every((row) => row.runId === null || row.actorKind === 'agent'))

  const sources = await app.orm.em
    .fork()
    .find(AgentEditSource, { document: documentId, regionId: regionIn(blocks) })

  assert.equal(sources.length, 1)
  assert.equal(sources[0]?.summary, '# From the ticket')

  // The room's chat is the prompt, and the person's own words reached the model.
  const last = asked.at(-1) as { messages: { role: string; content: unknown }[] }

  assert.equal(last.messages[0]?.role, 'system')
  assert.match(String(last.messages[0]?.content), /Be brief\./)
  assert.ok(last.messages.some((message) => message.role === 'user' && message.content === ASK))
})

test('an update to a missing agent answers no_such_agent before it reads the fields', async () => {
  const missing = '00000000-0000-4000-8000-000000000001'
  const answer = await send(`/agents/${missing}`, 'PATCH', {})

  assert.equal(answer.status, 404)
  assert.deepEqual(answer.body.error, { code: 'no_such_agent', params: {} })
})

test('a second ask waits while a run holds the lock', async () => {
  await setup()
  const documentId = await document('Busy document')
  let release = () => {}

  const held = new Promise<void>((resolve) => {
    release = resolve
  })

  script.push(async () => {
    await held

    return said('First.')
  })

  assert.equal((await ask(documentId, 'first')).status, 202)

  const refused = await ask(documentId, 'second')

  assert.equal(refused.status, 409)
  assert.deepEqual(refused.body.error, { code: 'agent_busy', params: {} })
  release()
  await waitFor(
    'the first run to finish',
    async () => (await replayed(documentId)).chat.length === 2,
  )

  const again = await ask(documentId, 'third')

  script.push(() => said('Third.'))

  assert.equal(again.status, 202)
  await waitFor(
    'the second run to finish',
    async () => (await replayed(documentId)).chat.length === 4,
  )
})

test('a device with no key is told to set the agent up', async () => {
  const made = await setup()
  const agent = made.agent as { id: string }

  const cleared = await send(`/agents/${agent.id}`, 'PATCH', {
    provider: 'opencode-go',
    name: 'You',
    model: MODEL,
    key: null,
  })

  assert.equal(cleared.status, 200)
  assert.equal((cleared.body.agent as { hasKey: boolean }).hasKey, false)

  const documentId = await document('No key')
  const refused = await ask(documentId, ASK)

  assert.equal(refused.status, 409)
  assert.deepEqual(refused.body.error, { code: 'agent_not_set_up', params: {} })
  assert.equal((await replayed(documentId)).chat.length, 0)

  // An agent that holds no key needs one before it can be saved again.
  const blank = await send(`/agents/${agent.id}`, 'PATCH', {
    provider: 'opencode-go',
    name: 'You',
    model: MODEL,
    key: ' ',
  })

  assert.equal(blank.status, 400)
  assert.deepEqual(blank.body.error, { code: 'field_required', params: { field: 'key' } })

  const listed = await send('/agents', 'GET')

  assert.equal(listed.status, 200)
  assert.deepEqual(
    (listed.body.agents as { hasKey: boolean }[]).map((one) => one.hasKey),
    [false],
  )
  assert.deepEqual(listed.body.providers, [
    { id: 'opencode-go', name: 'OpenCode Go', console: 'https://opencode.ai/console' },
  ])

  await setup()
})

test('a second agent joins the list, and the first one answers', async () => {
  await setup()

  const second = await send('/agents', 'POST', {
    provider: 'opencode-go',
    name: 'Reviewer',
    model: 'glm-5.3',
    effort: 'high',
    key: 'sk-second',
  })

  assert.equal(second.status, 201)
  assert.equal((second.body.agent as { effort: string }).effort, 'high')

  const listed = await send('/agents', 'GET')
  const names = (listed.body.agents as { name: string }[]).map((one) => one.name)

  assert.deepEqual(names, ['You', 'Reviewer'])

  const documentId = await document('Two agents')

  script.push(() => said('First.'))
  assert.equal((await ask(documentId, ASK)).status, 202)
  await waitFor(
    'the first agent to answer',
    async () => (await replayed(documentId)).chat.length === 2,
  )

  // The first agent holds no effort, so the request carries none.
  assert.equal((asked.at(-1) as Body).reasoning_effort, undefined)

  const key = await send(`/agents/${(second.body.agent as { id: string }).id}/key`, 'GET')

  assert.equal(key.status, 200)
  assert.equal(key.body.key, 'sk-second')
})

test('the effort an agent holds reaches the gateway', async () => {
  const made = await setup({ effort: 'max' })
  const agent = made.agent as { id: string; effort: string }

  assert.equal(agent.effort, 'max')

  const documentId = await document('Effort')

  script.push(() => said('Done.'))

  assert.equal((await ask(documentId, ASK)).status, 202)
  await waitFor('the run to answer', async () => (await replayed(documentId)).chat.length === 2)

  assert.equal((asked.at(-1) as Body).reasoning_effort, 'max')
})

test('a check asks the gateway before anything is saved', async () => {
  script.length = 0

  const answer = await send('/agent-check', 'POST', {
    provider: 'opencode-go',
    model: MODEL,
    key: API_KEY,
  })

  assert.equal(answer.status, 200)
  assert.deepEqual(answer.body, { result: { ok: true } })

  const empty = await send('/agent-check', 'POST', { provider: 'opencode-go', model: MODEL })

  assert.equal(empty.status, 400)
  assert.deepEqual(empty.body.error, { code: 'field_required', params: { field: 'key' } })
})

test('a run reports thinking in awareness while it works, and keeps no trail after', async () => {
  await setup()
  const documentId = await document('Watched document')
  let release = () => {}

  const held = new Promise<void>((resolve) => {
    release = resolve
  })

  script.push(async () => {
    await held

    return said('Thought about it.')
  })

  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: documentId,
    token: token(app.owner, 'user'),
    document: new Y.Doc(),
  })

  const agentState = () => {
    const awareness = provider.awareness

    if (awareness === null) {
      return undefined
    }

    for (const state of awareness.getStates().values()) {
      const gaff = (state as Record<string, unknown>).gaff as
        | { agent?: unknown; progress?: unknown }
        | undefined

      if (gaff?.agent === true) {
        return gaff
      }
    }

    return undefined
  }

  try {
    await waitFor('the observing window to sync', async () => provider.synced)
    assert.equal((await ask(documentId, 'Think out loud')).status, 202)

    await waitFor(
      'the thinking state in awareness',
      async () => agentState()?.progress === 'thinking',
    )

    release()
    await waitFor(
      'the reply in the chat',
      async () => (await replayed(documentId)).chat.length === 2,
    )
    await waitFor('the agent to leave awareness', async () => agentState() === undefined)

    const { chat } = await replayed(documentId)

    assert.deepEqual(
      chat.map((entry: { text: string }) => entry.text),
      ['Think out loud', 'Thought about it.'],
    )
  } finally {
    release()
    provider.destroy()
  }
})

test('a write streams into the room in chunks', async () => {
  await setup()
  const documentId = await document('Streaming document')
  const body = `# Ticket\n\n${'word '.repeat(80)}`.trim()

  script.push(
    () => called('edit_document', { edits: [{ op: 'insert', markdown: body }] }),
    () => said('Streamed.'),
  )

  const doc = new Y.Doc()
  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: documentId,
    token: token(app.owner, 'user'),
    document: doc,
  })

  const reported: string[] = []

  provider.awareness?.on('change', () => {
    for (const state of provider.awareness?.getStates().values() ?? []) {
      const gaff = (state as Record<string, unknown>).gaff as
        | { progress?: unknown; place?: { text?: unknown } | null }
        | undefined

      if (typeof gaff?.progress === 'string') {
        reported.push(`${gaff.progress}:${gaff.place?.text ?? ''}`)
      }
    }
  })

  try {
    await waitFor('the observing window to sync', async () => provider.synced)
    assert.equal((await ask(documentId, 'Write a long block')).status, 202)

    const seen = new Set<number>()
    const deadline = Date.now() + WAIT_MS

    while (Date.now() < deadline) {
      seen.add(readBlocks(doc).reduce((length, block) => length + block.text.length, 0))

      if ((await replayed(documentId)).chat.length === 2) {
        break
      }

      await sleep(PATIENCE_MS)
    }

    const { text, blocks } = await replayed(documentId)
    const full = blocks.reduce((length, block) => length + block.text.length, 0)

    assert.match(text, /word word word/)
    assert.ok(
      reported.includes('insert_markdown:Ticket'),
      `the write reported no place, only ${[...new Set(reported)].join(', ')}`,
    )
    assert.ok(
      [...seen].some((length) => length > 0 && length < full),
      `no partial write was seen, only ${[...seen].sort((one, other) => one - other).join(', ')}`,
    )
  } finally {
    provider.destroy()
    doc.destroy()
  }
})

test('edit_document inserts between blocks and edits words inside a block', async () => {
  await setup()
  const documentId = await document('Insert and edit')

  script.push(
    () => called('edit_document', { edits: [{ op: 'insert', markdown: '# Top\n\nold words' }] }),
    (body) => {
      const found = /wrote region r_[\w-]+ blocks (b:[0-9a-f]+) (b:[0-9a-f]+)/.exec(
        JSON.stringify(body),
      )

      assert.ok(found, 'the model is told both handles')

      return called('edit_document', {
        edits: [
          { op: 'insert', after: found[1], markdown: 'Middle' },
          { op: 'edit', block: found[2], find: 'old', replace: 'new' },
        ],
      })
    },
    () => said('Inserted and edited.'),
  )

  assert.equal((await ask(documentId, 'Make it so')).status, 202)
  await waitFor('the reply in the chat', async () => (await replayed(documentId)).chat.length === 2)

  assert.equal((await replayed(documentId)).text, '# Top\n\nMiddle\n\nnew words')
})

test('block claims refuse another run and release with the run', () => {
  const doc = new Y.Doc()
  const one = '00000000-0000-4000-8000-000000000001' as never
  const two = '00000000-0000-4000-8000-000000000002' as never
  const owner = app.owner

  assert.deepEqual(
    lockBlocks(doc, {
      runId: one,
      ownerId: owner,
      blocks: ['b1', 'b2'],
      until: Date.now() + 60000,
    }),
    { ok: true },
  )
  assert.ok(
    'conflict' in
      lockBlocks(doc, { runId: two, ownerId: owner, blocks: ['b2'], until: Date.now() + 60000 }),
  )
  assert.equal(claimsOf(doc).length, 1)
  assert.equal(unlockBlocks(doc, one, null), 2)
  assert.equal(claimsOf(doc).length, 0)
})

test('the writer of a chat line is named by the users route', async () => {
  const users = await send('/users', 'GET')

  assert.equal(users.status, 200)
  assert.deepEqual(
    (users.body.users as { id: UserId }[]).map((user) => user.id),
    [app.owner],
  )
})

test('the first write into a document holding only a blank block replaces it', async () => {
  await setup()
  const documentId = await document('Blank before write')
  const doc = new Y.Doc()
  const provider = new HocuspocusProvider({
    url: app.url.replace(/^http/, 'ws'),
    name: documentId,
    token: token(app.owner, 'user'),
    document: doc,
  })

  try {
    await waitFor('the observing window to sync', async () => provider.synced)
    doc.transact(() => {
      doc.getArray(BLOCKS).push([blockMap({ id: newBlockId(), kind: 'text', text: '' })])
    })
    await waitFor(
      'the blank block in the room',
      async () => (await replayed(documentId)).blocks.length === 1,
    )

    script.push(
      () =>
        called('edit_document', {
          edits: [{ op: 'insert', markdown: '# Fresh\n\nbody' }],
        }),
      () => said('Written.'),
    )

    assert.equal((await ask(documentId, 'Write it')).status, 202)
    await waitFor(
      'the reply in the chat',
      async () => (await replayed(documentId)).chat.length === 2,
    )

    const { blocks } = await replayed(documentId)

    assert.deepEqual(
      blocks.map((block) => [block.kind, block.text]),
      [
        ['heading1', 'Fresh'],
        ['text', 'body'],
      ],
    )
  } finally {
    provider.destroy()
    doc.destroy()
  }
})
