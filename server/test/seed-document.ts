import { createOrm } from '../src/db/orm.ts'
import { seedDocument } from './support.ts'

const orm = await createOrm()
await orm.migrator.up()

const id = await seedDocument(orm.em)

console.log(id)
await orm.close()
