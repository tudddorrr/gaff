import type { Source } from './sources.ts'
import { checkTrello } from './trello.ts'

// One request that proves the fields answer, answered as the status the service gave it and, when
// the service names one, the field it turned down. 0 is a service that did not answer at all.
export async function check(
  source: string,
  values: Record<string, string>,
): Promise<{ status: number; field?: string }> {
  switch (source as Source) {
    case 'trello':
      return checkTrello(values)
  }
}
