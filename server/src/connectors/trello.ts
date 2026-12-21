import type { EntityManager } from '@mikro-orm/sql'
import { UniqueConstraintViolationException } from '@mikro-orm/sql'
import type { UserId } from '../db/ids.ts'
import type { Source } from './sources.ts'
import { Connector } from '../db/entities/Connector.ts'
import { ExternalResource } from '../db/entities/ExternalResource.ts'
import { newId } from '../db/ids.ts'

export const SOURCE: Source = 'trello'

// The one host Trello documents. A test rewrites it at `fetch`, so this never becomes config.
const TRELLO_API = 'https://api.trello.com'

// A card that has not been read this hour is read again, so a comment added since still lands.
const FRESH_MS = 60 * 60 * 1000
// The newest comments say why a card moved. Older ones crowd out its description.
const COMMENTS = 5
// A board can hold hundreds of cards, and the model gets the head of it.
const CARDS = 100
const TIMEOUT_MS = 10_000
// A card takes `members` as a boolean, where a board takes `all`: Trello answers 400 to anything
// else, which a read reported as a card that would not open. The labels ride in `fields`.
const CARD_FIELDS = 'name,desc,due,closed,shortUrl,idList,labels'
const OPEN = 'open'

export type Ref = { source: Source; externalId: string }

export type Read = { ok: true; markdown: string; ref: Ref } | { ok: false; said: string }
export type Listed = { ok: true; markdown: string } | { ok: false; said: string }

type Card = {
  id?: string
  name?: string
  desc?: string
  due?: string | null
  closed?: boolean
  shortUrl?: string
  labels?: { name?: string; color?: string }[]
  members?: { fullName?: string; username?: string }[]
  list?: { name?: string }
  checklists?: { name?: string; checkItems?: { name?: string; state?: string }[] }[]
}

type Comment = {
  date?: string
  memberCreator?: { fullName?: string; username?: string }
  data?: { text?: string }
}

type List = { id?: string; name?: string }

type Mini = { name?: string; shortUrl?: string; idList?: string }

const CARD = /trello\.com\/c\/([A-Za-z0-9]+)/i
const BOARD = /trello\.com\/b\/([A-Za-z0-9]+)/i

export function cardLink(id: string): string {
  return `https://trello.com/c/${id}`
}

// The one place a source turns an id back into a link, so the agent never spells a url of its own.
export function linkFor(source: string, externalId: string): string | null {
  return source === SOURCE ? cardLink(externalId) : null
}

function cardId(link: string): string | null {
  return CARD.exec(link)?.[1] ?? null
}

function boardId(link: string): string | null {
  return BOARD.exec(link)?.[1] ?? null
}

type Fetched =
  | { ok: true; body: unknown }
  // `said` is the words the service answered with, which name the field it turned down.
  | { ok: false; status: number; said: string }
type Found<T> = { ok: true; body: T } | { ok: false; said: string }

// A card belongs to one account, so the first connector that answers holds it.
async function firstRead<T>(
  connectors: Connector[],
  ask: (values: Record<string, string>) => Promise<Fetched>,
): Promise<Found<T>> {
  const statuses: number[] = []

  for (const connector of connectors) {
    const answer = await ask(connector.values)

    if (answer.ok) {
      return { ok: true, body: answer.body as T }
    }

    statuses.push(answer.status)
  }

  return { ok: false, said: miss(statuses) }
}

async function trello(
  path: string,
  values: Record<string, string>,
  query: Record<string, string> = {},
): Promise<Fetched> {
  const url = new URL(`${TRELLO_API}/1${path}`)

  url.searchParams.set('key', values.key ?? '')
  url.searchParams.set('token', values.token ?? '')

  for (const [name, value] of Object.entries(query)) {
    url.searchParams.set(name, value)
  }

  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(TIMEOUT_MS) })

    if (!response.ok) {
      return { ok: false, status: response.status, said: await response.text() }
    }

    return { ok: true, body: await response.json() }
  } catch {
    return { ok: false, status: 0, said: '' }
  }
}

// What went wrong, in the words the model can pass on.
function why(status: number): string {
  if (status === 0) {
    return 'Trello did not answer, so check that this device is online.'
  }

  if (status === 401 || status === 403) {
    return 'Trello refused the key or the token.'
  }

  return `Trello answered ${status}.`
}

// Every connector but the one that holds a card reads it as a miss, so a 404 is the normal case.
function miss(statuses: number[]): string {
  return why(statuses.find((status) => status !== 404) ?? statuses.at(-1) ?? 404)
}

function person(who: { fullName?: string; username?: string } | undefined): string {
  return who?.fullName || who?.username || 'Someone'
}

function render(card: Card, comments: Comment[], id: string): string {
  const lines = [`## ${card.name ?? 'Untitled card'}`, '']
  const labels = (card.labels ?? []).map((label) => label.name || label.color || '').filter(Boolean)
  const members = (card.members ?? []).map(person).filter(Boolean)
  const facts = []

  if (card.list?.name) {
    facts.push(`- List: ${card.list.name}`)
  }

  if (labels.length > 0) {
    facts.push(`- Labels: ${labels.join(', ')}`)
  }

  if (members.length > 0) {
    facts.push(`- Members: ${members.join(', ')}`)
  }

  if (card.due) {
    facts.push(`- Due: ${card.due.slice(0, 10)}`)
  }

  facts.push(`- Link: ${card.shortUrl ?? cardLink(id)}`)

  if (card.closed) {
    facts.push('- Closed')
  }

  lines.push(...facts)

  if (card.desc?.trim()) {
    lines.push('', card.desc.trim())
  }

  for (const checklist of card.checklists ?? []) {
    lines.push('', `### ${checklist.name ?? 'Checklist'}`)

    for (const item of checklist.checkItems ?? []) {
      lines.push(`- [${item.state === 'complete' ? 'x' : ' '}] ${item.name ?? ''}`)
    }
  }

  if (comments.length > 0) {
    lines.push('', '### Comments')

    for (const comment of comments) {
      const day = comment.date?.slice(0, 10) ?? ''
      const text = (comment.data?.text ?? '').replaceAll('\n', ' ')

      lines.push(`- ${person(comment.memberCreator)}${day === '' ? '' : ` ${day}`}: ${text}`)
    }
  }

  // A card is outside text, and a marker inside it would close this block or name another one.
  // The zero-width space after the two brackets keeps the sentence readable and the marker dead.
  return lines.join('\n').replaceAll('<!--', '<!--\u200b')
}

function boards(lists: List[], cards: Mini[], only: string | null): string {
  const sections: string[] = []
  const open = cards.slice(0, CARDS)

  for (const list of lists) {
    if (only !== null && (list.name ?? '').toLowerCase() !== only.toLowerCase()) {
      continue
    }

    const held = open.filter((card) => card.idList === list.id)

    if (held.length === 0) {
      continue
    }

    sections.push([`## ${list.name ?? 'Untitled list'}`, ...held.map(cardLine)].join('\n'))
  }

  return sections.join('\n\n')
}

function cardLine(card: Mini): string {
  return `- ${card.name ?? 'Untitled card'} ${card.shortUrl ?? ''}`.trimEnd()
}

async function remember(
  em: EntityManager,
  owner: UserId,
  id: string,
  card: Card,
  markdown: string,
): Promise<void> {
  const scoped = em.fork()
  const held = await scoped.findOne(ExternalResource, {
    ownerId: owner,
    source: SOURCE,
    externalId: id,
  })
  const row =
    held ??
    scoped.create(ExternalResource, {
      id: newId<'ExternalResource'>(),
      ownerId: owner,
      source: SOURCE,
      externalId: id,
      title: '',
      body: '',
      raw: null,
      fetchedAt: new Date(),
    })

  row.title = card.name ?? id
  row.body = markdown
  row.raw = card
  row.fetchedAt = new Date()

  scoped.persist(row)

  try {
    await scoped.flush()
  } catch (error) {
    if (!(error instanceof UniqueConstraintViolationException)) {
      throw error
    }

    // Another run read the same card first and its row stands, which is the same text.
  }
}

async function connected(em: EntityManager, owner: UserId): Promise<Connector[]> {
  return em
    .fork()
    .find(Connector, { ownerId: owner, source: SOURCE }, { orderBy: { createdAt: 'asc' } })
}

const NO_CONNECTOR = 'This device has no Trello connector. Add one in settings.'

// The member a key belongs to is the cheapest read that needs both fields. Trello names the field
// it turned down, so the dialog can stand its line under that box.
export async function checkTrello(
  values: Record<string, string>,
): Promise<{ status: number; field?: string }> {
  const answer = await trello('/members/me', values, { fields: 'username' })

  if (answer.ok) {
    return { status: 200 }
  }

  if (answer.said.includes('token')) {
    return { status: answer.status, field: 'token' }
  }

  if (answer.said.includes('key')) {
    return { status: answer.status, field: 'key' }
  }

  return { status: answer.status }
}

export async function readCard(em: EntityManager, owner: UserId, link: string): Promise<Read> {
  const id = cardId(link)

  if (id === null) {
    return {
      ok: false,
      said: 'That is not a Trello card link. Paste the card, which looks like https://trello.com/c/...',
    }
  }

  const ref: Ref = { source: SOURCE, externalId: id }
  const held = await em.fork().findOne(ExternalResource, {
    ownerId: owner,
    source: SOURCE,
    externalId: id,
  })

  if (held !== null && Date.now() - held.fetchedAt.getTime() < FRESH_MS) {
    return { ok: true, markdown: held.body, ref }
  }

  const connectors = await connected(em, owner)

  if (connectors.length === 0) {
    return { ok: false, said: NO_CONNECTOR }
  }

  const read = await firstRead<{ card: Card; comments: Comment[] }>(connectors, async (values) => {
    const card = await trello(`/cards/${id}`, values, {
      fields: CARD_FIELDS,
      list: 'true',
      members: 'true',
      checklists: 'all',
    })

    if (!card.ok) {
      return card
    }

    // The card answered, so this is the account that holds it, and its comments come from there.
    const comments = await trello(`/cards/${id}/actions`, values, {
      filter: 'commentCard',
      limit: String(COMMENTS),
    })

    return {
      ok: true,
      body: {
        card: card.body as Card,
        comments: comments.ok ? (comments.body as Comment[]) : [],
      },
    }
  })

  if (!read.ok) {
    return { ok: false, said: `No connector could read ${cardLink(id)}. ${read.said}` }
  }

  const markdown = render(read.body.card, read.body.comments, id)

  await remember(em, owner, id, read.body.card, markdown)

  return { ok: true, markdown, ref }
}

export async function listCards(
  em: EntityManager,
  owner: UserId,
  link: string,
  only: string | null,
): Promise<Listed> {
  const id = boardId(link)

  if (id === null) {
    return {
      ok: false,
      said: 'That is not a Trello board link. Paste the board, which looks like https://trello.com/b/...',
    }
  }

  const connectors = await connected(em, owner)

  if (connectors.length === 0) {
    return { ok: false, said: NO_CONNECTOR }
  }

  const read = await firstRead<{ lists: List[]; cards: Mini[] }>(connectors, async (values) => {
    const lists = await trello(`/boards/${id}/lists`, values, { fields: 'name', filter: OPEN })

    if (!lists.ok) {
      return lists
    }

    const cards = await trello(`/boards/${id}/cards`, values, {
      fields: 'name,shortUrl,idList',
      filter: OPEN,
    })

    if (!cards.ok) {
      return cards
    }

    return { ok: true, body: { lists: lists.body as List[], cards: cards.body as Mini[] } }
  })

  if (!read.ok) {
    return { ok: false, said: `No connector could read ${link}. ${read.said}` }
  }

  const body = boards(read.body.lists, read.body.cards, only)

  if (body === '') {
    return { ok: false, said: `${link} has no open card${only === null ? '' : ` in ${only}`}.` }
  }

  return { ok: true, markdown: body }
}
