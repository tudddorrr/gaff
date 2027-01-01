import type { EntityManager } from '@mikro-orm/sql'
import type { FolderId } from '../db/ids.ts'
import { Folder } from '../db/entities/Folder.ts'

// Two folders of one level never share a name, so the tree stays readable.
export async function freeName({
  em,
  parent,
  wanted,
  itself,
}: {
  em: EntityManager
  parent: Folder | null
  wanted: string
  itself?: FolderId
}): Promise<string> {
  const siblings = await em.find(Folder, { parent }, { fields: ['id', 'name'] })
  const taken = new Set(
    siblings.filter((folder) => folder.id !== itself).map((folder) => folder.name),
  )

  return nextFree(wanted, taken)
}

// A taken name gets the next number, so two rows never read the same.
export function nextFree(wanted: string, taken: Set<string>): string {
  if (!taken.has(wanted)) {
    return wanted
  }

  for (let count = 2; ; count += 1) {
    const candidate = `${wanted} ${count}`

    if (!taken.has(candidate)) {
      return candidate
    }
  }
}
