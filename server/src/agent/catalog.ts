import { readFile, stat, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { z } from 'zod'
import { DATA_DIR } from '../env.ts'

// A test reads its own catalog, so the one source a device reads may be pointed elsewhere.
const SOURCE = process.env.GAFF_MODELS_API ?? 'https://models.dev/api.json'
// The last catalog a device read, so a form opens with models and no network.
const FILE = join(DATA_DIR, 'models.json')
// A catalog a day old still answers, and is then read again.
const DAY = 24 * 60 * 60 * 1000
const WAIT_MS = 8000

// One model as a page shows it: the name, and the efforts it takes when it takes any.
export type ModelView = {
  id: string
  name: string
  efforts: Array<string>
}

const ModelSchema = z.object({
  name: z.string().optional(),
  tool_call: z.boolean().optional(),
  modalities: z.object({ output: z.array(z.string()).optional() }).optional(),
  reasoning_options: z
    .array(z.object({ type: z.string().optional(), values: z.array(z.string()).optional() }))
    .optional(),
})

const EntrySchema = z.object({ models: z.record(z.string(), z.unknown()).optional() })

const CatalogSchema = z.record(z.string(), z.unknown())

function effortsOf(model: z.infer<typeof ModelSchema>): Array<string> {
  const effort = model.reasoning_options?.find((option) => option.type === 'effort')

  return effort?.values ?? []
}

// The chat models that call tools, by name. A run has no use for the rest, so they never reach a page.
export function modelsOf(provider: string, catalog: unknown): Array<ModelView> {
  const entries = CatalogSchema.safeParse(catalog)

  if (!entries.success) {
    return []
  }

  const entry = EntrySchema.safeParse(entries.data[provider])

  if (!entry.success || entry.data.models === undefined) {
    return []
  }

  const found: Array<ModelView> = []

  for (const [id, raw] of Object.entries(entry.data.models)) {
    const model = ModelSchema.safeParse(raw)

    if (!model.success) {
      continue
    }

    const name = model.data.name?.trim() ?? ''

    if (
      model.data.tool_call !== true ||
      name === '' ||
      !(model.data.modalities?.output ?? []).includes('text')
    ) {
      continue
    }

    found.push({ id, name, efforts: effortsOf(model.data) })
  }

  return found.sort((a, b) => a.name.localeCompare(b.name))
}

async function stored(): Promise<{ at: number; catalog: unknown } | null> {
  try {
    return { at: (await stat(FILE)).mtimeMs, catalog: JSON.parse(await readFile(FILE, 'utf8')) }
  } catch {
    return null
  }
}

async function fetched(): Promise<{ catalog: unknown } | null> {
  try {
    const response = await fetch(SOURCE, { signal: AbortSignal.timeout(WAIT_MS) })

    if (!response.ok) {
      console.error('gaff: the model catalog answered', response.status)

      return null
    }

    const catalog: unknown = await response.json()

    await writeFile(FILE, JSON.stringify(catalog))

    return { catalog }
  } catch (error) {
    // The form says the list never arrived. This line says why, for the log.
    console.error('gaff: could not read the model catalog', error)

    return null
  }
}

let held: { at: number; catalog: unknown } | null = null

// Read when a form asks for it, never at boot. A read that fails answers with the last one kept.
export async function models(provider: string): Promise<Array<ModelView>> {
  if (held !== null && Date.now() - held.at < DAY) {
    return modelsOf(provider, held.catalog)
  }

  const fresh = await fetched()

  if (fresh !== null) {
    held = { at: Date.now(), catalog: fresh.catalog }

    return modelsOf(provider, fresh.catalog)
  }

  const last = held ?? (await stored())

  if (last === null) {
    return []
  }

  held = last

  return modelsOf(provider, last.catalog)
}
