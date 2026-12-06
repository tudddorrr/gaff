import { Document } from '../src/db/entities/Document.ts'
import { newId } from '../src/db/ids.ts'
import { createOrm } from '../src/db/orm.ts'

// A sync room needs a row, and the document API that creates one arrives in step 2.
const orm = await createOrm()
await orm.migrator.up()

const id = newId<'Document'>()
const now = new Date()

await orm.em.fork().insert(Document, {
  id,
  title: 'Sync spike',
  position: 1,
  ownerId: newId<'User'>(),
  createdAt: now,
  updatedAt: now,
})

console.log(id)
await orm.close()
