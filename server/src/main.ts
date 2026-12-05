import type { AddressInfo } from 'node:net'
import { assertFreeServer, publish, unpublish } from './address.ts'
import { createOrm } from './db/orm.ts'
import { PORT, SYNC_PORT } from './env.ts'
import { startHttp } from './http/app.ts'
import { startSync } from './sync/server.ts'

function bound(server: { address(): string | AddressInfo | null }): AddressInfo {
  const address = server.address()

  if (address === null || typeof address === 'string') {
    throw new Error('server did not bind a tcp address')
  }

  return address
}

await assertFreeServer()

const orm = await createOrm()
await orm.migrator.up()

const sync = await startSync(SYNC_PORT)
const http = await startHttp(PORT)

const httpPort = bound(http.server).port
const syncPort = bound(sync.httpServer).port

await publish(`http://127.0.0.1:${httpPort}`, `ws://127.0.0.1:${syncPort}`)

async function shutdown() {
  await unpublish()
  await http.close()
  await sync.destroy()
  await orm.close()
  process.exit(0)
}

process.on('SIGINT', shutdown)
process.on('SIGTERM', shutdown)
