import type { RunContext } from './context.ts'
import { connectorTools } from './connectors.ts'
import { documentTools } from './document.ts'
import { statusTool } from './status.ts'

export type { Place, RunContext } from './context.ts'

export async function tools(run: RunContext) {
  return {
    ...documentTools(run),
    ...statusTool(run),
    ...(await connectorTools(run)),
  }
}
