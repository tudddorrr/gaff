import type { AddressInfo } from 'node:net'
import { assertFreeServer, publish, unpublish } from './address.ts'
import { localUser } from './db/local-user.ts'
import { createOrm } from './db/orm.ts'
import { starterDocument } from './db/starter-document.ts'
import { PORT } from './env.ts'
import { startHttp } from './http/app.ts'
import { createSync } from './sync/server.ts'

function bound(server: { address(): string | AddressInfo | null }): AddressInfo {
  const address = server.address()

  if (address === null || typeof address === 'string') {
    throw new Error('server did not bind a tcp address')
  }

  return address
}

export async function start() {
  await assertFreeServer()

  const orm = await createOrm()
  await orm.migrator.up()

  const owner = await localUser(orm.em)

  await starterDocument(orm.em, owner)

  const sync = createSync(orm.em)
  const http = await startHttp(PORT, sync.upgrade, { em: orm.em, owner, rooms: sync.rooms })
  const url = `http://127.0.0.1:${bound(http.server).port}`

  await publish(url, owner)

  return {
    url,
    owner,
    orm,
    async stop() {
      await unpublish()
      // Close the sockets first: an upgraded connection keeps http.close() waiting.
      await sync.close()
      await http.close()
      await orm.close()
    },
  }
}
