import type { Service } from './sources.ts'

// Any MCP server a person points at. Its dialog asks for the address and nothing else.
export const customService: Service = {
  id: 'mcp',
  label: 'Custom MCP',
  placeholder: 'Unique name for this connector',
  fields: [
    {
      name: 'url',
      label: 'Server URL',
      secret: false,
      placeholder: 'https://example.com/mcp',
    },
  ],
  presetUrl: '',
}
