import { mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { connect } from 'node:net'
import { join } from 'node:path'
import type { UserId } from './db/ids.ts'
import { DATA_DIR } from './env.ts'

const FILE = join(DATA_DIR, 'server.url')

function listening(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = connect({ host: '127.0.0.1', port })

    socket.setTimeout(150)
    socket.once('connect', () => {
      socket.destroy()
      resolve(true)
    })
    socket.once('timeout', () => {
      socket.destroy()
      resolve(false)
    })
    socket.once('error', () => resolve(false))
  })
}

export async function assertFreeServer(): Promise<void> {
  const previous = await readFile(FILE, 'utf8').catch(() => null)
  const port = previous?.match(/^http\s+\S+:(\d+)/m)?.[1]

  if (port && (await listening(Number(port)))) {
    throw new Error(`another gaff server already owns ${DATA_DIR}`)
  }
}

export async function publish(http: string, user: UserId): Promise<void> {
  // A first boot names a data directory nothing has created yet.
  await mkdir(DATA_DIR, { recursive: true })
  await writeFile(FILE, `http ${http}\nuser ${user}\n`)
}

export function unpublish(): Promise<void> {
  return rm(FILE, { force: true })
}
