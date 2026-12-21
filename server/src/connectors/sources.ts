export type Field = {
  // The key this field's value sits under in `connector.values`.
  name: string
  label: string
  secret: boolean
}

export type Step = {
  title: string
  field?: string
  body?: string
  // `{field}` stands for a box's value, filled from the boxes as they stand.
  link?: { label: string; href: string }
}

export type Service = {
  id: Source
  label: string
  fields: Field[]
  steps: Step[]
}

export const SOURCES = ['trello'] as const

export type Source = (typeof SOURCES)[number]

export const SERVICES: Record<Source, Service> = {
  trello: {
    id: 'trello',
    label: 'Trello',
    fields: [
      { name: 'key', label: 'API key', secret: true },
      { name: 'token', label: 'Token', secret: true },
    ],
    steps: [
      {
        title: 'Create a Power-Up',
        body: 'After creating a Power-Up, visit the Trello Auth page and generate an API key.',
        link: { label: 'Open Power-Ups', href: 'https://trello.com/apps/admin/new' },
      },
      { title: 'API key', field: 'key' },
      {
        title: 'Allow access',
        body: 'Give your Power-Up access, then copy the token it shows.',
        link: {
          label: 'Open Trello',
          href: 'https://trello.com/1/authorize?key={key}&scope=read&expiration=never&response_type=token&name=Gaff',
        },
      },
      { title: 'Token', field: 'token' },
    ],
  },
}

// A row written by another build carries a service this one does not know, and no read can use it.
export function knownSource(raw: string): Source | null {
  return SOURCES.find((source) => source === raw) ?? null
}
