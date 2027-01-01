import type { ToolSet } from 'ai'
import { jsonSchema, tool } from 'ai'
import type { Ref } from '../../connectors/mcp/tools.ts'
import type { JsonObject } from '../../json.ts'
import type { RunContext } from './context.ts'
import { callTool, connectorsOf, isReadTool, listTools, refOf } from '../../connectors/mcp/tools.ts'
import { linkFor } from '../../connectors/sources.ts'
import { sourcesOf } from '../sources.ts'
import { NOTHING } from './context.ts'

function slug(text: string): string {
  return text
    .toLowerCase()
    .replaceAll(/[^a-z0-9]+/g, '_')
    .replaceAll(/^_+|_+$/g, '')
}

function nameFor(connector: string, tool: string, used: Set<string>): string {
  const raw = `${slug(connector) || 'connector'}_${slug(tool) || 'tool'}`
  const base = /^[a-z]/.test(raw) ? raw : `c_${raw}`
  let name = base.slice(0, 64)
  let n = 2

  while (used.has(name)) {
    const suffix = `_${n}`

    name = `${base.slice(0, 64 - suffix.length)}${suffix}`
    n += 1
  }

  used.add(name)

  return name
}

function why(status: number, said: string): string {
  if (status === 0) {
    return 'The server did not answer, so check that this device is online.'
  }

  if (status === 401 || status === 403) {
    return `The server refused the connector's credentials. ${said}`
  }

  if (status === 200) {
    return said
  }

  return `The server answered ${status}.`
}

function rememberRef(run: RunContext, ref: Ref): void {
  if (!run.refs.some((one) => one.source === ref.source && one.externalId === ref.externalId)) {
    run.refs.push(ref)
  }
}

export async function connectorTools(run: RunContext) {
  const connectors = await connectorsOf(run.em, run.owner)
  const used = new Set<string>()
  const exposed: ToolSet = {}

  for (const connector of connectors) {
    const tools = await listTools(run.em, connector)

    if (tools === null) {
      continue
    }

    for (const one of tools) {
      if (!isReadTool(one)) {
        continue
      }

      const name = nameFor(connector.name, one.name, used)
      const schema = one.inputSchema ?? { type: 'object', properties: {} }

      exposed[name] = tool({
        description:
          one.description === undefined
            ? `Call ${one.name} on the ${connector.name} connector.`
            : `${one.description} (${connector.name} connector)`,
        inputSchema: jsonSchema<JsonObject>(schema),
        execute: async (args) => {
          const answer = await callTool({ em: run.em, row: connector, tool: one.name, args })

          if (!answer.ok) {
            return why(answer.status, answer.said)
          }

          const id = refOf(answer.value)

          if (id !== null) {
            rememberRef(run, { source: connector.source, externalId: id })
          }

          return answer.text
        },
      })
    }
  }

  return {
    ...exposed,
    list_used_context: tool({
      description: 'Name the sources behind the block this run wrote last.',
      inputSchema: NOTHING,
      execute: async () => {
        await run.progress('list_used_context')

        if (run.last === null) {
          return 'this run has not written a block yet'
        }

        const sources = await sourcesOf(run.em, run.document, run.last)

        if (sources.every((source) => source.refs.length === 0)) {
          return `block ${run.last} came from no outside source`
        }

        return sources
          .flatMap((source) =>
            source.refs.map((ref) => {
              const where = linkFor(ref.source, ref.externalId) ?? `${ref.source} ${ref.externalId}`

              return `${where}: ${source.summary ?? ''}`
            }),
          )
          .join('\n')
      },
    }),
  }
}
