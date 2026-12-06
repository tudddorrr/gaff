import type { Folder } from '../db/entities/Folder.ts'
import type { FolderId } from '../db/ids.ts'

export function parentsOf(folders: Folder[]): Map<string, string | null> {
  return new Map(folders.map((folder) => [folder.id, folder.parent?.id ?? null]))
}

export function subtree(folders: Folder[], root: FolderId): FolderId[] {
  const ids = new Set<string>([root])
  let grew = true

  while (grew) {
    grew = false

    for (const folder of folders) {
      const parent = folder.parent?.id

      if (parent !== undefined && ids.has(parent) && !ids.has(folder.id)) {
        ids.add(folder.id)
        grew = true
      }
    }
  }

  return [...ids] as FolderId[]
}

// A folder that would end up inside itself is refused.
export function inside(
  parents: Map<string, string | null>,
  child: FolderId,
  parent: FolderId,
): boolean {
  let current: string | null = parent

  while (current !== null) {
    if (current === child) {
      return true
    }

    current = parents.get(current) ?? null
  }

  return false
}
