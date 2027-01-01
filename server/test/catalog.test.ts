import assert from 'node:assert/strict'
import { test } from 'node:test'
import { modelsOf } from '../src/agent/catalog.ts'

// A catalog shaped as models.dev serves it, holding one model of each kind a page must refuse.
const CATALOG = {
  'opencode-go': {
    models: {
      'glm-5.3': {
        name: 'GLM-5.3',
        tool_call: true,
        modalities: { output: ['text'] },
        reasoning_options: [{ type: 'effort', values: ['low', 'high'] }],
      },
      'beam-contributor': {
        name: 'Beam Contributor',
        tool_call: true,
        modalities: { output: ['text'] },
        reasoning_options: [],
      },
      'image-only': { name: 'Image Only', tool_call: true, modalities: { output: ['image'] } },
      'no-tools': { name: 'No Tools', tool_call: false, modalities: { output: ['text'] } },
      unnamed: { tool_call: true, modalities: { output: ['text'] } },
    },
  },
  elsewhere: { models: { other: { name: 'Other', tool_call: true } } },
}

void test('a form offers the chat models that call tools, by name', () => {
  assert.deepEqual(
    modelsOf('opencode-go', CATALOG).map((model) => [model.id, model.name]),
    [
      ['beam-contributor', 'Beam Contributor'],
      ['glm-5.3', 'GLM-5.3'],
    ],
  )
})

void test('a model carries the efforts it reasons at, and none when it has none', () => {
  const [beam, glm] = modelsOf('opencode-go', CATALOG)

  assert.deepEqual(glm?.efforts, ['low', 'high'])
  assert.deepEqual(beam?.efforts, [])
})

void test('a catalog that never arrived, or holds no such provider, offers nothing', () => {
  assert.deepEqual(modelsOf('opencode-go', null), [])
  assert.deepEqual(modelsOf('nowhere', CATALOG), [])
  assert.deepEqual(modelsOf('opencode-go', {}), [])
})
