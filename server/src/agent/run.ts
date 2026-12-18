import type { EntityManager } from '@mikro-orm/sql'
import { createOpenAICompatible } from '@ai-sdk/openai-compatible'
import { APICallError, generateText, stepCountIs } from 'ai'
import type { AgentRunId, DocumentId, UserId } from '../db/ids.ts'
import type { Room, Rooms } from '../sync/server.ts'
import type { Credentials } from './agents.ts'
import type { ChatEntry } from './chat.ts'
import type { Place } from './tools.ts'
import { newId } from '../db/ids.ts'
import { firstAgent } from './agents.ts'
import { appendChat, readChat } from './chat.ts'
import { claim, LOCK_MS, release } from './locks.ts'
import { sessionHeaders } from './session.ts'
import { tools } from './tools.ts'

// A run that keeps calling tools is stopped, so one ask cannot spend without end.
const MAX_STEPS = 12
// The last lines of the chat are the prompt, so a long room does not grow the bill.
const HISTORY = 20

const SYSTEM = [
  'You write in a shared markdown document.',
  'Use read_document to get a handle for every block. Use edit_document to insert, replace, delete, or edit text in blocks. Use lock_blocks and unlock_blocks to claim blocks while editing them.',
  'Use read_trello_card when the person names a Trello card, and list_trello_cards to see what a board holds.',
  'Answer in the chat in a few sentences. Do not repeat a block you just wrote.',
].join(' ')

// The chat is the only surface a person watches, so a run that ends in silence says so there.
const FAILED = 'The run failed. Try again.'

// A model that answered at all told us why, and the reason is what a person needs to fix it.
function failed(error: unknown): string {
  if (!(error instanceof APICallError) || error.statusCode === undefined) {
    return FAILED
  }

  // The address is the server's now, so the two a person can fix are the model and the key.
  return `The model answered ${error.statusCode}. Check the model and the key in settings.`
}

// A model that writes only into the document still owes the chat one line.
const EMPTY = 'Done. Nothing to add.'

export type Asked = {
  document: DocumentId
  author: UserId
  text: string
}

export type Outcome = { message: ChatEntry } | { refused: 'agent_busy' | 'agent_not_set_up' }

type Run = {
  room: Room
  em: EntityManager
  document: DocumentId
  author: UserId
  runId: AgentRunId
  profile: Credentials
}

function model(run: Run) {
  const provider = createOpenAICompatible({
    name: 'gaff',
    baseURL: run.profile.baseUrl,
    apiKey: run.profile.key,
    headers: sessionHeaders(run.profile.provider, run.document),
  })

  return provider.chatModel(run.profile.model)
}

function reply(run: Run, text: string): ChatEntry {
  return { authorId: run.author, agent: true, text: text.trim() || EMPTY }
}

async function say(room: Room, entry: ChatEntry): Promise<void> {
  try {
    await room.transact((doc) => appendChat(doc, entry))
  } catch (error) {
    // The document is gone or its row was deleted, and the chat has nowhere to land.
    console.error('gaff: could not write to the chat', error)
  }
}

// The current step rides awareness, so every window and a late joiner read it from the room
// and no progress line is written into the log. A report that fails loses only the live line.
async function progress(run: Run, step: string, place?: Place, line?: number): Promise<void> {
  try {
    await run.room.aware({
      name: run.profile.name,
      progress: step,
      // A step that changes nothing carries no place or line, and clears the ones before it.
      place: place ?? null,
      line: line ?? null,
    })
    // One turn of the event loop, so the awareness flush carries this state before the next
    // step overwrites it. A short write otherwise flashes past unbroadcast.
    await new Promise<void>((resolve) => setImmediate(resolve))
  } catch (error) {
    console.error(`gaff: agent run ${run.runId} could not report ${step}`, error)
  }
}

async function answer(run: Run): Promise<void> {
  try {
    await progress(run, 'thinking')
    const history = await run.room.read(readChat)
    const result = await generateText({
      // Each model call is a thinking step, and each tool call replaces it until the next one.
      onStepStart: async () => {
        await progress(run, 'thinking')
      },
      model: model(run),
      system:
        run.profile.instructions === null ? SYSTEM : `${SYSTEM}\n\n${run.profile.instructions}`,
      messages: history.slice(-HISTORY).map((entry) => ({
        role: entry.agent ? ('assistant' as const) : ('user' as const),
        content: entry.text,
      })),
      tools: tools({
        room: run.room,
        em: run.em,
        document: run.document,
        owner: run.author,
        runId: run.runId,
        name: run.profile.name,
        last: null,
        from: null,
        progress: (step, place, line) => progress(run, step, place, line),
      }),
      stopWhen: stepCountIs(MAX_STEPS),
      // A level the model lists is the level it reasons at. A model with no levels sends none.
      providerOptions:
        run.profile.effort === null ? undefined : { gaff: { reasoningEffort: run.profile.effort } },
    })

    await say(run.room, reply(run, result.text))
  } catch (error) {
    console.error(`gaff: agent run ${run.runId} failed`, error)
    await say(run.room, reply(run, failed(error)))
  } finally {
    // A release that fails holds the document only until the claim's expiry.
    await run.room.aware(null).catch(() => {})
    await run.room.transact((doc) => release(doc, run.runId)).catch(() => {})
    await run.room.close()
  }
}

// Adds the message to the room and starts the run that answers it.
export async function ask(rooms: Rooms, em: EntityManager, asked: Asked): Promise<Outcome> {
  const profile = await firstAgent(em, asked.author)

  if (profile === null) {
    return { refused: 'agent_not_set_up' }
  }

  const runId = newId<'AgentRun'>()
  // The run keeps its own room open to its end, and the message goes in as the person who typed it.
  const room = await rooms.open(asked.document, {
    actorId: asked.author,
    actorKind: 'agent',
    runId,
  })
  const claimed = await room.read((doc) =>
    claim(doc, { runId, ownerId: asked.author, until: Date.now() + LOCK_MS }),
  )

  if (!claimed) {
    await room.close()

    return { refused: 'agent_busy' }
  }

  const message: ChatEntry = { authorId: asked.author, agent: false, text: asked.text }

  try {
    const person = await rooms.open(asked.document, {
      actorId: asked.author,
      actorKind: 'user',
      runId: null,
    })

    await person.transact((doc) => appendChat(doc, message))
    await person.close()
  } catch (error) {
    await room.transact((doc) => release(doc, runId)).catch(() => {})
    await room.close()

    throw error
  }

  const run: Run = {
    room,
    em,
    document: asked.document,
    author: asked.author,
    runId,
    profile: { ...profile, instructions: profile.instructions?.trim() || null },
  }

  // The route has answered, so a run that fails after this point has only the log to tell.
  void answer(run).catch((error: unknown) => {
    console.error(`gaff: agent run ${run.runId} did not finish`, error)
  })

  return { message }
}
