import { Server } from '@hocuspocus/server'
import { HOST } from '../env.ts'

export async function startSync(port: number) {
  const server = new Server({ port, address: HOST })

  await server.listen()

  return server
}
