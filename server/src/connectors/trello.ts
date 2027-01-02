import type { Service } from './sources.ts'

export const TRELLO_MCP = 'https://mcp.trello.com/v1'

export const trelloService: Service = {
  id: 'trello',
  label: 'Trello',
  placeholder: 'Unique name for this connector',
  fields: [],
  presetUrl: TRELLO_MCP,
  // A short card id turns back into the card's link. Anything else is its own link.
  linkFor: (externalId) =>
    /^[A-Za-z0-9]+$/.test(externalId) ? `https://trello.com/c/${externalId}` : null,
}
