import type { AddressInfo } from 'node:net'
import { createServer } from 'node:http'

// A model that answers one tool call and then a line of text, so a flow can run an agent
// without a key. It prints its own url and is killed with its parent.
const HEADING = '## Ticket ABC-1'
const BODY = 'A body the model wrote.'
const ANSWER = 'I wrote the block.'

type Message = { content?: unknown; tool_calls?: unknown[] }

function completion(message: Message) {
  return {
    id: 'chatcmpl-stub',
    object: 'chat.completion',
    created: 0,
    model: 'stub',
    choices: [{ index: 0, message, finish_reason: 'stop' }],
    usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
  }
}

function answer(calls: number) {
  if (calls === 0) {
    return {
      role: 'assistant',
      content: null,
      tool_calls: [
        {
          id: 'call_1',
          type: 'function',
          function: {
            name: 'insert_markdown',
            arguments: JSON.stringify({ markdown: `${HEADING}\n\n${BODY}` }),
          },
        },
      ],
    }
  }

  return { role: 'assistant', content: ANSWER }
}

let calls = 0

const server = createServer((request, response) => {
  let raw = ''

  request.on('data', (chunk) => {
    raw += String(chunk)
  })
  request.on('end', () => {
    const body = completion(answer(calls))

    calls += 1
    response.setHeader('content-type', 'application/json')
    response.end(JSON.stringify(body))
  })
})

server.listen(0, '127.0.0.1', () => {
  console.log(`http://127.0.0.1:${(server.address() as AddressInfo).port}/v1`)
})
