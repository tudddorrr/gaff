import type { EntityManager } from '@mikro-orm/sql'
import type { ModelMessage } from 'ai'
import { createOpenAICompatible } from '@ai-sdk/openai-compatible'
import { APICallError, generateText, stepCountIs } from 'ai'
import type { AgentRunId, DocumentId, UserId } from '../db/ids.ts'
import type { Room, Rooms } from '../sync/server.ts'
import type { Credentials } from './agents.ts'
import type { ChatEntry } from './chat.ts'
import type { Place } from './tools/index.ts'
import type { Outcome as RunOutcome } from './usage.ts'
import { newId } from '../db/ids.ts'
import { firstAgent } from './agents.ts'
import { appendChat, readChat } from './chat.ts'
import { claim, LOCK_MS, release } from './locks.ts'
import { sessionHeaders } from './session.ts'
import { tools } from './tools/index.ts'
import { count, emptyTally, logUsage } from './usage.ts'

// A run that keeps calling tools is stopped, so one ask cannot spend without end.
const MAX_STEPS = 24
// The last lines of the chat are the prompt, so a long room does not grow the bill.
const HISTORY = 20

const SYSTEM = [
  'You write and edit a shared markdown document that people read and work in beside you.',
  'Keep the person watching oriented with set_status. Always call set_status before every other tool call and whenever you move to a new activity, so the status names the work you are about to do. Do not leave one status up for the whole run, and do not set a status for being done; your chat reply closes the run. Each status is a complete phrase that reads on its own, under 30 characters, in present tense, high level, like "Checking the backlog" or "Writing the summary". Do not put links, secrets, or details from sources in the status.',
  'You can use the connected sources tools to pull in what they hold. Each tool describes what it does and what arguments it takes, so use what fits the task. Use the smallest source call that answers the task, and do not fetch the same thing twice. What a block was written from is recorded so a person can ask where it came from, so never add a source or citation line to the page.',
  'The document is built from markdown blocks: headings, paragraphs, bulleted and numbered lists, task lists, tables, quotes, code blocks, images and dividers. Build the page with the blocks that fit the content: headings to split sections, a list for items that share a shape, a table to compare items across fields, a task list for checklists, a quote for quoted words, a code block for code or commands, a divider between long sections. Give each item its name and link.',
  'Write for the person reading the page: lead with what matters, keep paragraphs short, and leave out anything the document already says. Do not end with a summary of what you just wrote.',
  'Always end by answering in the chat in one or two sentences: what you changed, or why you wrote nothing. The chat gives the outcome, not a recap of the page, so do not repeat the document content, names, or details.',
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

// A run that stops without words gets one more ask, with the agent's own instructions in force,
// to say what happened. The note names the facts and the model puts them in its own words.
function outcomeNote(steps: number, wrote: boolean): string {
  if (steps >= MAX_STEPS) {
    return `You stopped at the limit of ${MAX_STEPS} steps. Tell the person in the chat, in one or two sentences, what you finished and what is still unfinished, without repeating the document content.`
  }

  return wrote
    ? 'Tell the person in the chat, in one or two sentences, what you changed in the document, without repeating its content.'
    : 'Tell the person in the chat, in one or two sentences, what happened. You did not change the document.'
}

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
  return { authorId: run.author, agent: true, text }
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
async function progress({
  run,
  step,
  status,
  place,
  line,
}: {
  run: Run
  step: string
  status?: string | null
  place?: Place
  line?: number
}): Promise<void> {
  try {
    await run.room.aware({
      name: run.profile.name,
      progress: step,
      status: status ?? null,
      // A step that changes nothing carries no place or line, and clears the ones before it.
      place: place ?? null,
      line: line ?? null,
    })
    // One turn of the event loop, so the awareness flush carries this state before the next
    // step overwrites it. A short write otherwise flashes past unbroadcast.
    await new Promise<void>((resolve) => {
      setImmediate(resolve)
    })
  } catch (error) {
    console.error(`gaff: agent run ${run.runId} could not report ${step}`, error)
  }
}

async function answer(run: Run): Promise<void> {
  const started = Date.now()
  const tally = emptyTally()
  let outcome: RunOutcome = 'failed'

  let currentStep = 'thinking'
  let currentPlace: Place | undefined
  let currentLine: number | undefined
  let currentStatus: string | null = null
  const report = () =>
    progress({
      run,
      step: currentStep,
      status: currentStatus,
      place: currentPlace,
      line: currentLine,
    })

  try {
    await report()
    const history = await run.room.read(readChat)
    const system =
      run.profile.instructions === null ? SYSTEM : `${SYSTEM}\n\n${run.profile.instructions}`
    const messages: Array<ModelMessage> = history.slice(-HISTORY).map((entry) => ({
      role: entry.agent ? ('assistant' as const) : ('user' as const),
      content: entry.text,
    }))
    const options =
      run.profile.effort === null ? undefined : { gaff: { reasoningEffort: run.profile.effort } }
    // The run's own context, read after the model stops, so the follow-up knows what it changed.
    const context = {
      room: run.room,
      em: run.em,
      document: run.document,
      owner: run.author,
      runId: run.runId,
      name: run.profile.name,
      last: null as string | null,
      refs: [],
      progress: (step: string, place?: Place, line?: number) => {
        currentStep = step
        currentPlace = place
        currentLine = line

        return report()
      },
      status: (text: string) => {
        currentStatus = text

        return report()
      },
    }
    const result = await generateText({
      // Each model call is a thinking step, and each tool call replaces it until the next one.
      onStepStart: async () => {
        currentStep = 'thinking'
        currentPlace = undefined
        currentLine = undefined

        await report()
      },
      model: model(run),
      system,
      messages,
      tools: await tools(context),
      stopWhen: stepCountIs(MAX_STEPS),
      onStepEnd: (step) => count(tally, step.usage),
      // A level the model lists is the level it reasons at. A model with no levels sends none.
      providerOptions: options,
    })

    let text = result.text.trim()

    // A model that stops without words, often at the step limit, still owes the chat an answer.
    // It gets one more call with the same system prompt and instructions, so the outcome comes
    // in its own words and not in ours.
    if (text === '') {
      currentStep = 'thinking'
      currentPlace = undefined
      currentLine = undefined
      await report()
      const said = result.steps.flatMap((step) => step.response.messages)
      const note = outcomeNote(result.steps.length, context.last !== null)
      const wrap = await generateText({
        model: model(run),
        system,
        messages: [...messages, ...said, { role: 'user' as const, content: note }],
        onStepEnd: (step) => count(tally, step.usage),
        providerOptions: options,
      })

      text = wrap.text.trim()
      outcome = text === '' ? 'silent' : 'wrapped'
    } else {
      outcome = 'answered'
    }

    if (text !== '') {
      await say(run.room, reply(run, text))
    } else {
      console.error(`gaff: agent run ${run.runId} ended without a chat line`)
    }
  } catch (error) {
    console.error(`gaff: agent run ${run.runId} failed`, error)
    await say(run.room, reply(run, failed(error)))
  } finally {
    await logUsage({
      at: new Date().toISOString(),
      run: run.runId,
      document: run.document,
      agent: run.profile.name,
      provider: run.profile.provider,
      model: run.profile.model,
      effort: run.profile.effort,
      outcome,
      ...tally,
      ms: Date.now() - started,
    })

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
