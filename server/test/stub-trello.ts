import type { AddressInfo } from 'node:net'
import { createServer } from 'node:http'
import { pathToFileURL } from 'node:url'
import { CARD, COMMENTS, ID, PLANTED, PLANTED_ID } from './trello-card.ts'

// A Trello that holds one card, so a flow can read it with no account. It prints its own url and
// is killed with its parent.
const KEY = 'stub-key'
const TOKEN = 'stub-token'

export type Asked = { path: string; key: string | null }

type Options = {
  key?: string
  token?: string
  asked?: Asked[]
}

export function createTrello(options: Options = {}) {
  const key = options.key ?? KEY
  const token = options.token ?? TOKEN
  const asked = options.asked ?? []

  const server = createServer((request, response) => {
    const url = new URL(request.url ?? '/', 'http://127.0.0.1')
    const given = url.searchParams.get('key')

    asked.push({ path: url.pathname, key: given })

    const answer = (body: unknown) => {
      response.setHeader('content-type', 'application/json')
      response.end(JSON.stringify(body))
    }

    if (given !== key) {
      response.statusCode = 401
      answer({ message: 'invalid key' })

      return
    }

    if (url.searchParams.get('token') !== token) {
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
        { name: 'Ship it', shortUrl: `https://trello.com/c/${ID}`, idList: 'l1' },
        { name: 'Shipped', shortUrl: 'https://trello.com/c/zZz99', idList: 'l2' },
      ])
    }

    response.statusCode = 404
    answer({ message: 'no such card' })
  })

  return { server, asked }
}

const entry = process.argv[1]

if (entry !== undefined && import.meta.url === pathToFileURL(entry).href) {
  const { server } = createTrello()

  server.listen(0, '127.0.0.1', () => {
    console.log(`http://127.0.0.1:${(server.address() as AddressInfo).port}`)
  })
}
