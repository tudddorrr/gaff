import type { UserId } from '../db/ids.ts'

// A block the agent owns opens with this line and closes with the line below, so a second ask can find it again.
export const CLOSE = '<!-- /agent -->'

const OPEN = '<!-- agent owner:'

export type Region = {
  owner: UserId
  id: string
}

export type Span = {
  // The first character of the opening line.
  start: number
  // The character after the newline that closes the block.
  end: number
  // The body, with the two marker lines taken out.
  body: string
}

function opening(region: Region): string {
  return `${OPEN}${region.owner} id:${region.id} -->`
}

export function block(region: Region, markdown: string): string {
  return `${opening(region)}\n${markdown.trim()}\n${CLOSE}\n`
}

// The marker names the region, so an ask to replace it finds one block and nothing else.
export function find(text: string, id: string): Span | null {
  const wanted = ` id:${id} -->`
  let cursor = 0

  while (cursor < text.length) {
    const start = text.indexOf(OPEN, cursor)

    if (start === -1) {
      return null
    }

    const line = text.indexOf('\n', start)
    const end = line === -1 ? text.length : line
    const head = text.slice(start, end)

    if (head.endsWith(wanted)) {
      return within(text, start, line)
    }

    cursor = end
  }

  return null
}

function within(text: string, start: number, line: number): Span | null {
  if (line === -1) {
    return null
  }

  const close = text.indexOf(CLOSE, line)

  if (close === -1) {
    return null
  }

  const after = close + CLOSE.length
  const end = text.startsWith('\n', after) ? after + 1 : after
  const body = text.slice(line + 1, close)

  return { start, end, body }
}
