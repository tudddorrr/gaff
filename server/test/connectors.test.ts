import type { AddressInfo } from 'node:net'
import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { BOARD_LINK, CARD, CARD_LINK, COMMENTS, ID, PLANTED, PLANTED_ID } from './trello-card.ts'

// Every request the connector makes, so a test can count them.
const asked: { path: string; key: string | null }[] = []

// A Trello that holds one card and one board, and refuses a key that is not `good`.
const trello = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1')
  const key = url.searchParams.get('key')

  asked.push({ path: url.pathname, key })

  const answer = (body: unknown) => {
    response.setHeader('content-type', 'application/json')
    response.end(JSON.stringify(body))
  }

  if (key !== 'good') {
    response.statusCode = 401
    answer({ message: 'invalid key' })

    return
  }

  if (url.pathname === '/1/members/me') {
    return answer({ username: 'ana' })
  }

  if (url.pathname === `/1/cards/${ID}`) {
    // A card takes `members` as a boolean, as Trello does, so a bad filter fails the read here.
    const members = url.searchParams.get('members')

    if (members !== null && members !== 'true' && members !== 'false') {
      response.statusCode = 400
      answer({ message: 'invalid value for members' })

      return
    }

    return answer(CARD)
  }

  if (url.pathname === `/1/cards/${ID}/actions`) {
    return answer(COMMENTS)
  }

  if (url.pathname === `/1/cards/${PLANTED_ID}`) {
    return answer(PLANTED)
  }

  if (url.pathname === '/1/boards/bDb12XyZ/lists') {
    return answer([
      { id: 'l1', name: 'Doing' },
      { id: 'l2', name: 'Done' },
    ])
  }

  if (url.pathname === '/1/boards/bDb12XyZ/cards') {
    return answer([
      { name: 'Ship it', shortUrl: CARD_LINK, idList: 'l1' },
      { name: 'Shipped', shortUrl: 'https://trello.com/c/zZz99', idList: 'l2' },
    ])
  }

  response.statusCode = 404
  answer({})
})

await new Promise<void>((resolve) => trello.listen(0, '127.0.0.1', resolve))

// The connector calls the real host, and this harness is what points it here instead.
process.env.STUB_TRELLO = `http://127.0.0.1:${(trello.address() as AddressInfo).port}`
await import('./fake-trello.ts')

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-connectors-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { CLOSE } = await import('../src/agent/regions.ts')
const { listCards, readCard } = await import('../src/connectors/trello.ts')
const { ExternalResource } = await import('../src/db/entities/ExternalResource.ts')

const app = await start()

after(async () => {
  trello.close()
  await app.stop()
})

type Answer = { status: number; body: Record<string, unknown> }
type Held = { id: string; name: string; source: string; values: Record<string, string> }

async function call(method: string, path: string, payload?: unknown): Promise<Answer> {
  const response = await fetch(`${app.url}${path}`, {
    method,
    headers: payload === undefined ? {} : { 'content-type': 'application/json' },
    body: payload === undefined ? undefined : JSON.stringify(payload),
  })
  const text = await response.text()

  return { status: response.status, body: text === '' ? {} : JSON.parse(text) }
}

async function held(): Promise<Held[]> {
  const { body } = await call('GET', '/connectors')

  return body.connectors as Held[]
}

// The services the page draws its groups and its dialog from.
type Step = { title: string; field?: string; body?: string; link?: { label: string; href: string } }
type Service = {
  id: string
  label: string
  fields: { name: string; label: string }[]
  steps: Step[]
}

async function services(): Promise<Service[]> {
  const { body } = await call('GET', '/connectors')

  return body.services as Service[]
}

// Each test starts from the connectors it names, so none of them leans on the one before.
async function device(...connectors: [name: string, key: string][]): Promise<Held[]> {
  for (const connector of await held()) {
    await call('DELETE', `/connectors/${connector.id}`)
  }

  await app.orm.em.fork().nativeDelete(ExternalResource, {})

  const made: Held[] = []

  for (const [name, key] of connectors) {
    const created = await call('POST', '/connectors', { source: 'trello' })
    const { id } = created.body.connector as Held
    const saved = await call('PATCH', `/connectors/${id}`, {
      name,
      values: { key, token: 'token-1' },
    })

    assert.equal(saved.status, 200, JSON.stringify(saved.body))
    made.push(saved.body.connector as Held)
  }

  return made
}

function read() {
  return readCard(app.orm.em, app.owner, CARD_LINK)
}

test('the services travel with the rows, so the page names none of them', async () => {
  const [trello] = await services()

  assert.equal(trello?.id, 'trello')
  assert.equal(trello?.label, 'Trello')
  assert.deepEqual(
    trello?.fields.map((field) => field.name),
    ['key', 'token'],
  )
  // The steps lead to the values: the Power-Ups page, the two boxes, and the page that mints a
  // token from the key.
  assert.deepEqual(
    trello?.steps.map((step) => step.title),
    ['Create a Power-Up', 'API key', 'Allow access', 'Token'],
  )
  assert.deepEqual(
    trello?.steps.filter((step) => step.field !== undefined).map((step) => step.field),
    ['key', 'token'],
  )
  assert.match(
    trello?.steps.find((step) => step.link?.href.includes('authorize'))?.link?.href ?? '',
    /key=\{key\}/,
  )
})

test('a read walks the connectors until one holds the card', async () => {
  await device(['Personal', 'bad'], ['Work', 'good'])

  const card = await read()

  assert.equal(card.ok, true, card.ok ? '' : card.said)
  assert.ok(card.ok)

  const { markdown } = card

  for (const wanted of [
    '## Ship the connector',
    '- List: Doing',
    '- Labels: ship',
    '- Members: Ana Diaz',
    '- Due: 2026-02-01',
    `- Link: ${CARD_LINK}`,
    'Write the docs.',
    '- [x] Docs',
    '- [ ] Tests',
    '### Comments',
    'Bo Chen 2026-01-20: Blocked on review',
  ]) {
    assert.ok(markdown.includes(wanted), `${JSON.stringify(wanted)} is missing from\n${markdown}`)
  }

  // The first connector is refused and the second answers, so the card is named once.
  assert.deepEqual(
    asked.map((one) => one.key),
    ['bad', 'good', 'good'],
  )
})

test('a marker inside a card cannot close or forge the block it lands in', async () => {
  await device(['Work', 'good'])

  const card = await readCard(app.orm.em, app.owner, `https://trello.com/c/${PLANTED_ID}`)

  assert.ok(card.ok)
  // The words stay, and neither marker survives as one, so a card cannot close the block early
  // or name another block from inside this one.
  assert.ok(card.markdown.includes('agent owner:someone'), card.markdown)
  assert.ok(!card.markdown.includes('<!-- agent owner:'), card.markdown)
  assert.ok(!card.markdown.includes(CLOSE), card.markdown)
})

test('a read inside the hour comes from the row, not from Trello', async () => {
  await device(['Work', 'good'])
  await read()

  const before = asked.length
  const card = await read()

  assert.ok(card.ok)
  assert.equal(asked.length, before, 'the cache row was not used')
})

test('one card is one cache row', async () => {
  await device(['Work', 'good'])
  await read()
  await read()

  const rows = await app.orm.em.fork().find(ExternalResource, { externalId: ID })

  assert.equal(rows.length, 1)
  assert.equal(rows[0]?.title, 'Ship the connector')
})

test('a card older than the hour is read again', async () => {
  await device(['Work', 'good'])
  await read()

  const em = app.orm.em.fork()
  const row = await em.findOneOrFail(ExternalResource, { externalId: ID })

  row.fetchedAt = new Date(Date.now() - 2 * 60 * 60 * 1000)
  await em.flush()

  const before = asked.length
  const card = await read()

  assert.ok(card.ok)
  assert.ok(asked.length > before, 'a stale card answered from the row')
})

test('a connector takes the next free name', async () => {
  await device()

  const again = await call('POST', '/connectors', { name: 'Work', source: 'trello' })
  const second = await call('POST', '/connectors', { name: 'Work', source: 'trello' })

  assert.equal((again.body.connector as Held).name, 'Work')
  assert.equal((second.body.connector as Held).name, 'Work 2')
})

test('a new row lands unnamed and empty', async () => {
  await device()

  const { status, body } = await call('POST', '/connectors', { source: 'trello' })
  const connector = body.connector as Held

  assert.equal(status, 201)
  assert.equal(connector.name, '')
  assert.deepEqual(connector.values, {})
})

test('a service this build does not know is refused', async () => {
  await device()

  const refused = await call('POST', '/connectors', { name: 'Jira', source: 'jira' })

  assert.equal(refused.status, 400)
  assert.equal((refused.body.error as { code: string }).code, 'unknown_source')
})

test('a rename onto a taken name takes the next free one', async () => {
  const [, personal] = await device(['Work', 'good'], ['Personal', 'bad'])
  const renamed = await call('PATCH', `/connectors/${personal?.id}`, { name: 'Work' })

  assert.equal(renamed.status, 200)
  assert.equal((renamed.body.connector as Held).name, 'Work 2')
})

test('a blank box clears the value the row holds', async () => {
  const [work] = await device(['Work', 'good'])
  const cleared = await call('PATCH', `/connectors/${work?.id}`, { values: { key: '' } })

  assert.equal(cleared.status, 200)
  assert.equal((cleared.body.connector as Held).values.key, '')

  const [after] = await held()

  assert.equal(after?.values.key, '')
  assert.equal(after?.values.token, 'token-1')
})

test('a box the service does not ask for is dropped', async () => {
  const [work] = await device(['Work', 'good'])
  const saved = await call('PATCH', `/connectors/${work?.id}`, {
    values: { key: 'k', site: 'nope' },
  })

  assert.equal(saved.status, 200)
  assert.deepEqual(Object.keys((saved.body.connector as Held).values).sort(), ['key', 'token'])
})

test('a check answers with the word the service gave it', async () => {
  const [work] = await device(['Work', 'good'])
  const good = await call('POST', `/connectors/${work?.id}/check`, {
    values: { key: 'good', token: 'token-1' },
  })
  const bad = await call('POST', `/connectors/${work?.id}/check`, {
    values: { key: 'bad', token: 'token-1' },
  })

  assert.equal(good.status, 200)
  assert.deepEqual(good.body, { ok: true })
  assert.equal(bad.status, 409)
  assert.equal((bad.body.error as { code: string }).code, 'connector_refused')

  // Trello's own words name the box, so the dialog can stand its line under it.
  const params = (bad.body.error as { params: { status: string; field: string } }).params

  assert.equal(params.status, '401')
  assert.equal(params.field, 'key')
})

test('a row with no name saves as nothing', async () => {
  const [work] = await device(['Work', 'good'])
  const refused = await call('PATCH', `/connectors/${work?.id}`, { name: '  ' })

  assert.equal(refused.status, 400)
  assert.equal((refused.body.error as { code: string }).code, 'field_required')
})

test('a board lists its open cards under their lists', async () => {
  await device(['Work', 'good'])

  const listed = await listCards(app.orm.em, app.owner, BOARD_LINK, null)

  assert.ok(listed.ok, listed.ok ? '' : listed.said)
  assert.ok(listed.markdown.includes(`## Doing\n- Ship it ${CARD_LINK}`))
  assert.ok(listed.markdown.includes('## Done\n- Shipped https://trello.com/c/zZz99'))

  const narrowed = await listCards(app.orm.em, app.owner, BOARD_LINK, 'done')

  assert.ok(narrowed.ok)
  assert.ok(!narrowed.markdown.includes('## Doing'), narrowed.markdown)
  assert.ok(narrowed.markdown.includes('Shipped'))
})

test('a link that names no card is answered in words', async () => {
  const wrong = await readCard(app.orm.em, app.owner, BOARD_LINK)
  const board = await listCards(app.orm.em, app.owner, CARD_LINK, null)

  assert.equal(wrong.ok, false)
  assert.ok(!wrong.ok && wrong.said.includes('not a Trello card link'))
  assert.equal(board.ok, false)
  assert.ok(!board.ok && board.said.includes('not a Trello board link'))
})

test('a device with no connector says so, and a removed one leaves the list', async () => {
  for (const connector of await device(['Work', 'good'], ['Personal', 'bad'])) {
    const gone = await call('DELETE', `/connectors/${connector.id}`)

    assert.equal(gone.status, 204, JSON.stringify(gone.body))
  }

  assert.deepEqual(await held(), [])

  const card = await read()

  assert.equal(card.ok, false)
  assert.ok(!card.ok && card.said.includes('no Trello connector'))
})
