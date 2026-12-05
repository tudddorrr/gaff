import { UnderscoreNamingStrategy } from '@mikro-orm/sql'

const SEPARATOR = /[^A-Za-z0-9]+/

function pascal(name: string): string {
  const words = name
    .split(SEPARATOR)
    .filter(Boolean)
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))

  return words.join('') || 'Migration'
}

export function migrationName(timestamp: string, name = 'migration'): string {
  return `${timestamp}${pascal(name)}`
}

export class NamingStrategy extends UnderscoreNamingStrategy {
  override classToMigrationName(_timestamp: string, name?: string): string {
    return pascal(name ?? 'migration')
  }
}
