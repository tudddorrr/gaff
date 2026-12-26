import type { FastifyInstance } from 'fastify'
import type { Deps } from '../deps.ts'
import { Document } from '../../db/entities/Document.ts'

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

type BodyMatch = { documentId: string; blockId: string | null; kind: string; line: string }

function matchIn(text: string, pattern: RegExp): string | null {
  const found = pattern.exec(text)

  if (found === null) return null

  const at = found.index
  const lineStart = text.lastIndexOf('\n', at - 1) + 1
  const next = text.indexOf('\n', at + found[0].length)
  const lineEnd = next === -1 ? text.length : next

  return text.slice(lineStart, lineEnd)
}

async function matchDocument(
  deps: Deps,
  document: Document,
  pattern: RegExp,
  lowerQuery: string,
): Promise<BodyMatch | null> {
  if (document.title.toLowerCase().includes(lowerQuery)) return null

  const blocks = await deps.rooms.blocks(document.id)

  for (const block of blocks) {
    const text = block.kind === 'image' ? (block.alt ?? '') : block.text
    const line = matchIn(text, pattern)

    if (line === null) continue

    return {
      documentId: document.id,
      blockId: block.id === '' ? null : block.id,
      kind: block.kind,
      line,
    }
  }

  return null
}

export function register(app: FastifyInstance, deps: Deps) {
  app.get('/documents/search', async (request) => {
    const raw = (request.query as Record<string, unknown>).q
    const query = typeof raw === 'string' ? raw.trim() : ''

    if (query === '') {
      return { matches: [] }
    }

    const pattern = new RegExp(escapeRegExp(query), 'i')
    const lowerQuery = query.toLowerCase()
    const documents = await deps.em.fork().find(Document, {}, { orderBy: { position: 'asc' } })
    const found = await Promise.all(
      documents.map((document) => matchDocument(deps, document, pattern, lowerQuery)),
    )
    const matches = found.filter((match): match is BodyMatch => match !== null)

    return { matches }
  })
}
