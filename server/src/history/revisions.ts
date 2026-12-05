export type UpdateMeta = {
  seq: number
  actorId: string
  actorKind: string
  runId: string | null
  createdAt: Date
}

export type Revision = {
  from: number
  to: number
  updates: number
  actorId: string
  actorKind: string
  runId: string | null
  startedAt: Date
  endedAt: Date
}

const GAP_MS = 60_000

function continues(revision: Revision, update: UpdateMeta): boolean {
  return (
    revision.actorId === update.actorId &&
    revision.actorKind === update.actorKind &&
    revision.runId === update.runId &&
    update.createdAt.getTime() - revision.endedAt.getTime() <= GAP_MS
  )
}

export function revisions(updates: UpdateMeta[]): Revision[] {
  const out: Revision[] = []

  for (const update of [...updates].sort((a, b) => a.seq - b.seq)) {
    const last = out.at(-1)

    if (last && continues(last, update)) {
      last.to = update.seq
      last.updates += 1
      last.endedAt = update.createdAt
      continue
    }

    out.push({
      from: update.seq,
      to: update.seq,
      updates: 1,
      actorId: update.actorId,
      actorKind: update.actorKind,
      runId: update.runId,
      startedAt: update.createdAt,
      endedAt: update.createdAt,
    })
  }

  return out
}
