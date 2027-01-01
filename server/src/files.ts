import { fileTypeFromBuffer } from 'file-type'
import { mkdir, readFile, unlink, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { newId } from './db/ids.ts'
import { DATA_DIR } from './env.ts'

export const MAX_FILE_BYTES = 10 * 1024 * 1024

export const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp']

const EXTENSION: Record<string, string> = {
  'image/png': 'png',
  'image/jpeg': 'jpg',
  'image/gif': 'gif',
  'image/webp': 'webp',
}

const MIME: Record<string, string> = {
  png: 'image/png',
  jpg: 'image/jpeg',
  gif: 'image/gif',
  webp: 'image/webp',
}

const NAME = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\.(png|jpg|gif|webp)$/i

function directory(): string {
  return join(DATA_DIR, 'files')
}

export async function sniffImage(bytes: Buffer): Promise<string | null> {
  const type = await fileTypeFromBuffer(bytes)

  if (type === undefined || extensionFor(type.mime) === null) {
    return null
  }

  return type.mime
}

export function extensionFor(mime: string): string | null {
  return EXTENSION[mime] ?? null
}

export function validName(name: string): boolean {
  return NAME.test(name)
}

export async function saveImage(bytes: Buffer, mime: string): Promise<string> {
  const extension = extensionFor(mime)

  if (extension === null) {
    throw new Error(`unsupported image type: ${mime}`)
  }

  const name = `${newId<'File'>()}.${extension}`
  const dir = directory()

  await mkdir(dir, { recursive: true })
  await writeFile(join(dir, name), bytes)

  return `/files/${name}`
}

export async function readImage(name: string): Promise<{ bytes: Buffer; mime: string } | null> {
  if (!validName(name)) {
    return null
  }

  const extension = name.slice(name.lastIndexOf('.') + 1).toLowerCase()
  const mime = MIME[extension]

  if (mime === undefined) {
    return null
  }

  try {
    const bytes = await readFile(join(directory(), name))

    return { bytes, mime }
  } catch {
    return null
  }
}

export async function removeImage(name: string): Promise<boolean> {
  if (!validName(name)) {
    return false
  }

  try {
    await unlink(join(directory(), name))

    return true
  } catch {
    return false
  }
}
