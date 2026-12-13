import type { SQLInputValue } from 'node:sqlite'
import { SqliteDialect } from 'kysely'

// A write that finds the file locked waits this long for the other connection before it fails.
// Two checkouts can open one database, so a failure here would reach a person as a lost click.
const BUSY_MS = 5000

// The same bridge from `node:sqlite` to Kysely that `NodeSqliteDialect` builds, open to the busy
// timeout that the kit's class leaves out. Held here because that class takes no options.
export function sqliteDialect(dbName: string): SqliteDialect {
  const { DatabaseSync } = process.getBuiltinModule('node:sqlite')

  return new SqliteDialect({
    database: async () => {
      const db = new DatabaseSync(dbName, { timeout: BUSY_MS })

      return {
        prepare(sql: string) {
          const stmt = db.prepare(sql)
          const params = (given: ReadonlyArray<unknown>) => given as SQLInputValue[]

          return {
            reader: /^\s*(select|pragma|explain|with)/i.test(sql) || /\breturning\b/i.test(sql),
            all: (given: ReadonlyArray<unknown>) => stmt.all(...params(given)),
            run: (given: ReadonlyArray<unknown>) => stmt.run(...params(given)),
            get: (given: ReadonlyArray<unknown>) => stmt.get(...params(given)),
            iterate: (given: ReadonlyArray<unknown>) => stmt.iterate(...params(given)),
          }
        },
        close() {
          db.close()
        },
      }
    },
  })
}
