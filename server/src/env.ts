import { homedir } from 'node:os'
import { join } from 'node:path'

export const LOOPBACK = '127.0.0.1'
export const HOST = process.env.GAFF_HOST ?? LOOPBACK
export const PORT = Number(process.env.GAFF_PORT ?? 0)
export const SYNC_PORT = Number(process.env.GAFF_SYNC_PORT ?? 0)
export const DATA_DIR = process.env.GAFF_DATA_DIR ?? defaultDataDir()

function defaultDataDir(): string {
  if (process.platform === 'darwin') {
    return join(homedir(), 'Library', 'Application Support', 'gaff')
  }

  if (process.platform === 'win32') {
    return join(process.env.APPDATA ?? homedir(), 'gaff')
  }

  return join(homedir(), '.local', 'share', 'gaff')
}
