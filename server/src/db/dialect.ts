import type { SQLInputValue } from 'node:sqlite'
import { SqliteDialect } from 'kysely'

// A write that finds the file locked waits this long for the other connection before it fails.
// Two checkouts can open one database, so a failure here would reach a person as a lost click.
const BUSY_MS = 5000

// A value the database can take, or a refusal: the driver accepts only these and a check here
// names the value that was wrong.
function isView(value: unknown): value is NodeJS.ArrayBufferView {
  return ArrayBuffer.isView(value)
}

function sqlValues(given: ReadonlyArray<unknown>): Array<SQLInputValue> {
  return given.map((value) => {
    if (
      value === null ||
      typeof value === 'number' ||
      typeof value === 'bigint' ||
      typeof value === 'string' ||
      isView(value)
    ) {
      return value
    }

    throw new TypeError(`unsupported sql value: ${typeof value}`)
  })
}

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
          return {
            reader: /^\s*(select|pragma|explain|with)/i.test(sql) || /\breturning\b/i.test(sql),
            all: (given: ReadonlyArray<unknown>) => stmt.all(...sqlValues(given)),
            run: (given: ReadonlyArray<unknown>) => stmt.run(...sqlValues(given)),
            get: (given: ReadonlyArray<unknown>) => stmt.get(...sqlValues(given)),
            iterate: (given: ReadonlyArray<unknown>) => stmt.iterate(...sqlValues(given)),
          }
        },
        close() {
          db.close()
        },
      }
    },
  })
}
