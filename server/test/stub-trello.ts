import type { AddressInfo } from 'node:net'
import { createServer } from 'node:http'
import { CARD, COMMENTS, ID } from './trello-card.ts'

// A Trello that holds one card, so a flow can read it with no account. It prints its own url and
// is killed with its parent.
const KEY = 'stub-key'
const TOKEN = 'stub-token'

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1')
  const answer = (body: unknown) => {
    response.setHeader('content-type', 'application/json')
    response.end(JSON.stringify(body))
  }

  if (url.searchParams.get('key') !== KEY) {
    response.statusCode = 401
    answer({ message: 'invalid key' })

    return
  }

  if (url.searchParams.get('token') !== TOKEN) {
    response.statusCode = 401
    answer({ message: 'invalid token' })

    return
  }

  if (url.pathname === '/1/members/me') {
    return answer({ username: 'ana' })
  }

  if (url.pathname === `/1/cards/${ID}`) {
    // Trello takes `members` as a boolean here and refuses anything else with a 400.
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

  response.statusCode = 404
  answer({ message: 'no such card' })
})

server.listen(0, '127.0.0.1', () => {
  console.log(`http://127.0.0.1:${(server.address() as AddressInfo).port}`)
})
