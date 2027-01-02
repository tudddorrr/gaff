import assert from 'node:assert/strict'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { z } from 'zod'
import type { Source } from '../src/connectors/sources.ts'
import type { JsonObject } from '../src/json.ts'
import { TRELLO_MCP } from '../src/connectors/trello.ts'
import { asId } from '../src/db/ids.ts'
import { CARD_LINK, UNCITED_LINK, createMcp } from './stub-mcp.ts'
import { client, portOf } from './support.ts'

// A Trello-shaped MCP server behind OAuth, the one host the Trello preset points at, plus three
// others that take a bearer token, a named header, and nothing at all.
const oauth = createMcp({ auth: 'oauth', resource: TRELLO_MCP })
const bearer = createMcp({ auth: 'token', token: 'good' })
const keyed = createMcp({ auth: 'header', header: 'x-api-key', token: 'good' })
const open = createMcp({ auth: 'none' })

for (const stub of [oauth, bearer, keyed, open]) {
  await new Promise<void>((resolve) => {
    stub.server.listen(0, '127.0.0.1', resolve)
  })
}

const at = (stub: ReturnType<typeof createMcp>) => `http://127.0.0.1:${portOf(stub.server)}`

// The connector calls the one host the Trello preset names, and this harness is what points it
// here instead.
process.env.STUB_MCP = at(oauth)
await import('./fake-mcp.ts')

process.env.GAFF_DATA_DIR = mkdtempSync(join(tmpdir(), 'gaff-connectors-'))
process.env.GAFF_PORT = '0'

const { start } = await import('../src/boot.ts')
const { callTool, connectorsOf, isReadTool, listTools, refOf } =
  await import('../src/connectors/mcp/tools.ts')

const app = await start()
const call = client(app)

after(async () => {
  for (const stub of [oauth, bearer, keyed, open]) {
    stub.server.close()
  }

  await app.stop()
})

const HeldSchema = z.object({
  id: z.string(),
  name: z.string(),
  source: z.string(),
  values: z.record(z.string(), z.string()),
})

type Held = z.infer<typeof HeldSchema>

const HeldList = z.array(HeldSchema)

const ServiceSchema = z.object({
  id: z.string(),
  label: z.string(),
  placeholder: z.string(),
  fields: z.array(z.object({ name: z.string(), label: z.string(), placeholder: z.string() })),
})

const Services = z.array(ServiceSchema)

const ErrorSchema = z.object({
  code: z.string(),
  params: z.record(z.string(), z.string()),
})

function errorOf(body: JsonObject) {
  return ErrorSchema.parse(body.error)
}

async function held(): Promise<Array<Held>> {
  const { body } = await call('GET', '/connectors')

  return HeldList.parse(body.connectors)
}

async function services(): Promise<Array<z.infer<typeof ServiceSchema>>> {
  const { body } = await call('GET', '/connectors')

  return Services.parse(body.services)
}

// Each test starts from the connectors it names, so none of them leans on the one before.
async function clear(): Promise<void> {
  for (const connector of await held()) {
    await call('DELETE', `/connectors/${connector.id}`)
  }
}

async function make(
  name: string,
  options: { source?: Source; url?: string; token?: string } = {},
): Promise<Held> {
  const source = options.source ?? 'trello'
  const created = await call('POST', '/connectors', { source })
  const { id } = HeldSchema.parse(created.body.connector)
  const values: Record<string, string> = {}

  if (options.url !== undefined) {
    values.url = options.url
  }

  if (options.token !== undefined) {
    values.token = options.token
  }

  const saved = await call('PATCH', `/connectors/${id}`, { name, values })

  assert.equal(saved.status, 200, JSON.stringify(saved.body))

  return HeldSchema.parse(saved.body.connector)
}

// Walks the sign-in the way a browser does: the consent page redirects to this device's own
// loopback route, which finishes the connector.
async function signIn(connector: Held): Promise<void> {
  const answer = await call('POST', `/connectors/${connector.id}/authorize`, {
    values: connector.values,
  })

  assert.equal(answer.status, 200, JSON.stringify(answer.body))

  const consent = await fetch(z.string().parse(answer.body.url), { redirect: 'manual' })
  const location = consent.headers.get('location') ?? ''
  const landing = await fetch(location)

  assert.ok(landing.ok, 'the sign-in did not land')
  assert.ok((await landing.text()).includes('Sign-in finished'))
}

// A connected Trello connector: one row, signed in through the browser.
async function device(name = 'Work'): Promise<Held> {
  await clear()
  const connector = await make(name)

  await signIn(connector)

  return (await held())[0]!
}

function rowOf(connector: Held) {
  return { id: asId<'Connector'>(connector.id), values: connector.values }
}

void test('the services travel with the rows, so the page names none of them', async () => {
  const list = await services()
  const trello = list.find((service) => service.id === 'trello')
  const mcp = list.find((service) => service.id === 'mcp')

  assert.equal(trello?.label, 'Trello')
  assert.equal(trello?.placeholder, 'Unique name for this connector')
  assert.deepEqual(trello?.fields, [])

  assert.equal(mcp?.label, 'Custom MCP')
  assert.equal(mcp?.placeholder, 'Unique name for this connector')
  assert.deepEqual(
    mcp?.fields.map((field) => field.label),
    ['Server URL'],
  )
  assert.equal(mcp?.fields[0]?.placeholder, 'https://example.com/mcp')
})

void test('a trello row starts on the preset address and a custom one on nothing', async () => {
  await clear()

  const trello = await call('POST', '/connectors', { source: 'trello' })
  const mcp = await call('POST', '/connectors', { source: 'mcp' })

  assert.equal(HeldSchema.parse(trello.body.connector).values.url, TRELLO_MCP)
  assert.deepEqual(HeldSchema.parse(mcp.body.connector).values, {})

  // The preset address is the server's own, so a box a person types into cannot move it.
  const row = HeldSchema.parse(trello.body.connector).id
  const moved = await call('PATCH', `/connectors/${row}`, { values: { url: 'http://elsewhere' } })

  assert.equal(HeldSchema.parse(moved.body.connector).values.url, TRELLO_MCP)
})

void test('a check learns what a server needs before any box is filled', async () => {
  await clear()

  const trello = await make('Trello', { source: 'trello' })
  const signing = await call('POST', `/connectors/${trello.id}/check`, { values: {} })

  assert.equal(signing.status, 200)
  assert.deepEqual(signing.body, {
    ok: true,
    connected: false,
    auth: 'oauth',
    field: '',
    header: '',
  })

  const tokenless = await make('Bearer', { source: 'mcp', url: `${at(bearer)}/v1` })
  const wantsToken = await call('POST', `/connectors/${tokenless.id}/check`, { values: {} })

  assert.deepEqual(wantsToken.body, {
    ok: true,
    connected: false,
    auth: 'token',
    field: 'token',
    header: 'authorization',
  })

  const keyless = await make('Keyed', { source: 'mcp', url: `${at(keyed)}/v1` })
  const wantsKey = await call('POST', `/connectors/${keyless.id}/check`, { values: {} })

  assert.deepEqual(wantsKey.body, {
    ok: true,
    connected: false,
    auth: 'header',
    field: 'token',
    header: 'x-api-key',
  })

  const nobody = await make('Open', { source: 'mcp', url: `${at(open)}/v1` })
  const answered = await call('POST', `/connectors/${nobody.id}/check`, { values: {} })

  assert.deepEqual(answered.body, { ok: true, connected: true, auth: 'none' })
  assert.equal((await held()).find((one) => one.id === nobody.id)?.values.auth, 'none')
})

void test('a wrong token is refused under its box and a right one connects', async () => {
  await clear()

  const connector = await make('Bearer', { source: 'mcp', url: `${at(bearer)}/v1` })

  const bad = await call('POST', `/connectors/${connector.id}/check`, {
    values: { token: 'bad' },
  })

  assert.equal(bad.status, 409)
  const params = errorOf(bad.body).params

  assert.equal(params.status, '401')
  assert.equal(params.field, 'token')

  const good = await call('POST', `/connectors/${connector.id}/check`, {
    values: { token: 'good' },
  })

  assert.deepEqual(good.body, { ok: true, connected: true, auth: 'token' })

  const row = (await held()).find((one) => one.id === connector.id)

  assert.equal(row?.values.auth, 'token')
  assert.equal(row?.values.header, 'authorization')

  const saved = await call('PATCH', `/connectors/${connector.id}`, {
    values: { token: 'good' },
  })

  assert.equal(saved.status, 200)
  assert.equal(HeldSchema.parse(saved.body.connector).values.token, 'good')
})

void test('a server that answers without auth takes no sign-in at all', async () => {
  await clear()

  const refused = await make('Open', { source: 'mcp', url: `${at(open)}/v1` })
  const answer = await call('POST', `/connectors/${refused.id}/authorize`, { values: {} })

  assert.equal(answer.status, 409)
  assert.equal(errorOf(answer.body).code, 'sign_in_failed')
})

void test('a sign-in registers a client, proofs itself and writes the row', async () => {
  await device()

  // One client was registered for one connector, carrying this device's own loopback route.
  assert.equal(oauth.registrations.length, 1)
  assert.deepEqual(oauth.registrations[0]?.redirect_uris, [`${app.url}/oauth/callback`])

  // The consent page took PKCE and the read-only scopes, and left the write one out.
  const consent = oauth.authorizations[0]

  assert.equal(consent?.code_challenge_method, 'S256')
  assert.equal(consent?.scope, 'offline_access read:board:trello read:card:trello')
  assert.equal(consent?.resource, TRELLO_MCP)

  // The row holds the tokens, and nothing a person had to paste.
  const row = (await held())[0]!

  assert.equal(row.values.auth, 'oauth')
  assert.equal(row.values.client_id, 'stub-client')
  assert.equal(row.values.access_token, oauth.exchanges.at(-1)?.access_token)
  assert.equal(row.values.refresh_token, oauth.exchanges.at(-1)?.refresh_token)

  // A check now says the row answers, and that its reads can name where they came from.
  const checked = await call('POST', `/connectors/${row.id}/check`, { values: {} })

  assert.deepEqual(checked.body, { ok: true, connected: true, auth: 'oauth' })
})

void test('a sign-in that has not landed yet asks for the sign-in, not a connected row', async () => {
  await clear()

  const row = await make('Work', { source: 'trello' })
  const start = await call('POST', `/connectors/${row.id}/authorize`, { values: {} })

  assert.equal(start.status, 200)

  // authorize writes the auth kind onto the row before the browser lands, and that alone must
  // never read as a finished sign-in.
  const checked = await call('POST', `/connectors/${row.id}/check`, { values: {} })

  assert.deepEqual(checked.body, {
    ok: true,
    connected: false,
    auth: 'oauth',
    field: '',
    header: '',
  })
})

void test('a sign-in for a new loopback address registers the app again', async () => {
  const held = await device()

  const before = oauth.registrations.length
  const { Connector } = await import('../src/db/entities/Connector.ts')
  const em = app.orm.em.fork()
  const row = await em.findOneOrFail(Connector, { id: asId<'Connector'>(held.id) })
  const id = row.id

  // The port a device publishes changes between boots, so the address the sign-in lands on does
  // too, and a client registered for the old one no longer matches. The tokens are gone, as they
  // are when a person is asked to sign in again.
  row.values = {
    ...row.values,
    redirect_uri: 'http://127.0.0.1:1/oauth/callback',
    access_token: '',
    refresh_token: '',
  }
  await em.flush()

  const answer = await call('POST', `/connectors/${id}/authorize`, { values: {} })

  assert.equal(answer.status, 200)
  assert.equal(oauth.registrations.length, before + 1)
  assert.deepEqual(oauth.registrations.at(-1)?.redirect_uris, [`${app.url}/oauth/callback`])
})

void test('a server lists its tools and write tools stay off', async () => {
  const connector = await device()
  const listed = await listTools(app.orm.em, rowOf(connector))

  assert.ok(listed)
  const read = listed.find((one) => one.name === 'trelloReadCard')
  const write = listed.find((one) => one.name === 'trelloWriteCard')

  assert.ok(read && isReadTool(read))
  assert.ok(write && !isReadTool(write))
  assert.equal(isReadTool({ name: 'deleteThing' }), false)
  assert.equal(isReadTool({ name: 'custom', annotations: { readOnlyHint: true } }), true)
})

void test('a tool call returns the server answer and names the card it came from', async () => {
  const connector = await device()
  const answer = await callTool({
    em: app.orm.em,
    row: rowOf(connector),
    tool: 'trelloReadCard',
    args: { action: 'get', cardIdOrUrl: CARD_LINK },
  })

  assert.ok(answer.ok, answer.ok ? '' : answer.said)
  assert.ok(answer.text.includes('Ship the connector'), answer.text)
  assert.equal(refOf(answer.value), CARD_LINK)

  const uncited = await callTool({
    em: app.orm.em,
    row: rowOf(connector),
    tool: 'trelloReadCard',
    args: { action: 'get', cardIdOrUrl: UNCITED_LINK },
  })

  assert.ok(uncited.ok)
  assert.equal(refOf(uncited.value), null)
})

void test('a tool call that names nothing is answered in words', async () => {
  const connector = await device()
  const wrong = await callTool({
    em: app.orm.em,
    row: rowOf(connector),
    tool: 'trelloReadCard',
    args: { action: 'get', cardIdOrUrl: 'https://trello.com/b/bDb12XyZ/board' },
  })

  assert.equal(wrong.ok, false)
  assert.ok(!wrong.ok && wrong.said.includes('No card matches'))
})

void test('a token that ran out is refreshed once, kept on the row and retried', async () => {
  const connector = await device()

  oauth.expireAccess()
  const beforeGrants = oauth.exchanges.filter((one) => one.grant_type === 'refresh_token').length
  const answer = await callTool({
    em: app.orm.em,
    row: rowOf(connector),
    tool: 'trelloReadCard',
    args: { action: 'get', cardIdOrUrl: CARD_LINK },
  })

  assert.ok(answer.ok, answer.ok ? '' : answer.said)

  // One refresh answered the one 401, and the new token carried the retry.
  const grants = oauth.exchanges.filter((one) => one.grant_type === 'refresh_token')

  assert.equal(grants.length, beforeGrants + 1)

  const last = oauth.exchanges.at(-1)
  const row = (await held())[0]!

  assert.equal(row.values.access_token, last?.access_token)
  assert.equal(row.values.refresh_token, last?.refresh_token)
})

void test('two calls that both answer 401 share one refresh', async () => {
  const connector = await device()

  oauth.expireAccess()

  const before = oauth.exchanges.filter((one) => one.grant_type === 'refresh_token').length
  const call = () =>
    callTool({
      em: app.orm.em,
      row: rowOf(connector),
      tool: 'trelloReadCard',
      args: { action: 'get', cardIdOrUrl: CARD_LINK },
    })
  const [one, two] = await Promise.all([call(), call()])

  assert.ok(one.ok)
  assert.ok(two.ok)

  const grants = oauth.exchanges.filter((exchange) => exchange.grant_type === 'refresh_token')

  assert.equal(grants.length - before, 1, 'the calls did not share one refresh')
})

void test('a grant the server expired asks for a person to sign in again', async () => {
  const connector = await device()

  oauth.expireAccess()
  oauth.revokeRefresh()

  const answer = await callTool({
    em: app.orm.em,
    row: rowOf(connector),
    tool: 'trelloReadCard',
    args: { action: 'get', cardIdOrUrl: CARD_LINK },
  })

  assert.equal(answer.ok, false)
  assert.ok(!answer.ok && answer.status === 401)

  const row = (await held())[0]!

  assert.equal(row.values.reconnect, 'true')

  const checked = await call('POST', `/connectors/${row.id}/check`, { values: {} })

  assert.equal(checked.status, 409)
  const params = errorOf(checked.body).params

  assert.equal(params.reconnect, 'true')
})

void test('a removed connector leaves the list', async () => {
  const connector = await device()
  const gone = await call('DELETE', `/connectors/${connector.id}`)

  assert.equal(gone.status, 204, JSON.stringify(gone.body))

  assert.deepEqual(await held(), [])
  assert.deepEqual(await connectorsOf(app.orm.em, app.owner), [])
})

void test('a connector takes the next free name', async () => {
  await clear()

  const again = await call('POST', '/connectors', { name: 'Work', source: 'trello' })
  const second = await call('POST', '/connectors', { name: 'Work', source: 'trello' })

  assert.equal(HeldSchema.parse(again.body.connector).name, 'Work')
  assert.equal(HeldSchema.parse(second.body.connector).name, 'Work 2')
})

void test('a rename onto a taken name takes the next free one', async () => {
  await clear()

  const work = await device('Work')
  await make('Personal', { source: 'mcp', url: `${at(open)}/v1` })

  const renamed = await call('PATCH', `/connectors/${work?.id}`, { name: 'Personal' })

  assert.equal(renamed.status, 200)
  assert.equal(HeldSchema.parse(renamed.body.connector).name, 'Personal 2')
})

void test('a blank box clears the value the row holds', async () => {
  await clear()

  const row = await make('Bearer', { source: 'mcp', url: `${at(bearer)}/v1`, token: 'good' })
  const cleared = await call('PATCH', `/connectors/${row.id}`, { values: { url: '', token: '' } })

  assert.equal(cleared.status, 200)
  assert.equal(HeldSchema.parse(cleared.body.connector).values.url, '')
})

void test('a box the service does not ask for is dropped', async () => {
  await clear()

  const row = await make('Custom', { source: 'mcp', url: `${at(open)}/v1` })
  const saved = await call('PATCH', `/connectors/${row.id}`, {
    values: { url: `${at(open)}/v1`, site: 'nope' },
  })

  assert.equal(saved.status, 200)
  assert.deepEqual(Object.keys(HeldSchema.parse(saved.body.connector).values).sort(), ['url'])
})

void test('a save keeps the sign-in the row already holds', async () => {
  const connector = await device()

  const saved = await call('PATCH', `/connectors/${connector.id}`, {
    name: 'Work',
    values: {},
  })

  const values = HeldSchema.parse(saved.body.connector).values

  assert.equal(values.auth, 'oauth')
  assert.equal(values.access_token, oauth.exchanges.at(-1)?.access_token)
})

void test('a row with no name saves as nothing', async () => {
  const connector = await device()

  const refused = await call('PATCH', `/connectors/${connector.id}`, { name: '  ' })

  assert.equal(refused.status, 400)
  assert.equal(errorOf(refused.body).code, 'field_required')
})
