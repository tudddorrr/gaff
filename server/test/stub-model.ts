import type { Server } from 'node:http'
import { createServer } from 'node:http'
import { pathToFileURL } from 'node:url'
import type { JsonObject } from '../src/json.ts'
import { isObj, parseJson } from '../src/json.ts'

// A model that answers one tool call and then a line of text, so a flow can run an agent
// without a key. It prints its own url and is killed with its parent.
// With STUB_CARD set it reads that link first, writes what it said, then names the
// block's source, so a flow proves the connector and the citation end to end.
const HEADING = '## Ticket ABC-1'
const BODY = 'A body the model wrote.'
const MARKDOWN = process.env.STUB_MARKDOWN ?? `${HEADING}\n\n${BODY}`
const ANSWER = 'I wrote the block.'
const LINK = process.env.STUB_CARD ?? ''
// A delay before each answer, so a flow can watch the window while a run works.
const DELAY = Number(process.env.STUB_DELAY ?? 0)

type Body = JsonObject
export type Message = { role?: string; content?: unknown; tool_calls?: Array<unknown> }

export function completion(message: Message) {
  return {
    id: 'chatcmpl-stub',
    object: 'chat.completion',
    created: 0,
    model: 'stub',
    choices: [{ index: 0, message, finish_reason: 'stop' }],
    usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
  }
}

export function call(id: string, name: string, args: unknown): Message {
  return {
    role: 'assistant',
    content: null,
    tool_calls: [{ id, type: 'function', function: { name, arguments: JSON.stringify(args) } }],
  }
}

// The words a tool answered with, whichever shape the provider put them in.
function held(value: unknown, out: Array<string>): void {
  if (Array.isArray(value)) {
    for (const one of value) {
      held(one, out)
    }

    return
  }

  if (typeof value !== 'object' || value === null) {
    return
  }

  for (const [key, one] of Object.entries(value)) {
    if (typeof one === 'string' && ['value', 'result', 'content', 'text'].includes(key)) {
      out.push(one)
    } else {
      held(one, out)
    }
  }
}

// The newest tool answer in the conversation, which is what a model writes from.
function lastAnswer(messages: unknown): string {
  if (!Array.isArray(messages)) {
    return ''
  }

  const answers: Array<string> = []

  for (const message of messages as Array<unknown>) {
    if (typeof message === 'object' && message !== null && 'role' in message) {
      if (message.role === 'tool') {
        held(message, answers)
      }
    }
  }

  return answers.at(-1) ?? ''
}

function connectorTool(body: Body): string {
  const tools = body.tools

  if (!Array.isArray(tools)) {
    return ''
  }

  for (const one of tools) {
    if (
      isObj(one) &&
      isObj(one.function) &&
      typeof one.function.name === 'string' &&
      /trelloreadcard/i.test(one.function.name)
    ) {
      return one.function.name
    }
  }

  return ''
}

function answer(calls: number, body: Body): Message {
  if (LINK !== '') {
    if (calls === 0) {
      return call('call_1', connectorTool(body), { action: 'get', cardIdOrUrl: LINK })
    }

    if (calls === 1) {
      return call('call_2', 'edit_document', {
        edits: [{ op: 'insert', markdown: lastAnswer(body.messages) }],
      })
    }

    if (calls === 2) {
      return call('call_3', 'list_used_context', {})
    }

    if (calls === 3) {
      return { role: 'assistant', content: `Written from ${lastAnswer(body.messages)}` }
    }

    return { role: 'assistant', content: ANSWER }
  }

  if (calls === 0) {
    return call('call_1', 'edit_document', {
      edits: [{ op: 'insert', markdown: MARKDOWN }],
    })
  }

  return { role: 'assistant', content: ANSWER }
}

let calls = 0

function portOf(one: Server): number {
  const address = one.address()

  if (address === null || typeof address === 'string') {
    throw new Error('the stub model is not listening')
  }

  return address.port
}

const server = createServer((request, response) => {
  let raw = ''

  request.on('data', (chunk) => {
    raw += String(chunk)
  })
  request.on('end', () => {
    void (async () => {
      if (DELAY > 0) {
        await new Promise((resolve) => {
          setTimeout(resolve, DELAY)
        })
      }

      const parsed = parseJson(raw === '' ? '{}' : raw)
      const body: Body = isObj(parsed) ? parsed : {}
      const message = answer(calls, body)

      calls += 1
      response.setHeader('content-type', 'application/json')
      response.end(JSON.stringify(completion(message)))
    })()
  })
})

const entry = process.argv[1]

if (entry !== undefined && import.meta.url === pathToFileURL(entry).href) {
  server.listen(0, '127.0.0.1', () => {
    console.log(`http://127.0.0.1:${portOf(server)}/v1`)
  })
}
