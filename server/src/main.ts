import { start } from './boot.ts'

const app = await start()

async function shutdown() {
  await app.stop()
  process.exit(0)
}

process.on('SIGINT', () => {
  void shutdown()
})
process.on('SIGTERM', () => {
  void shutdown()
})
