import type { EntityManager } from '@mikro-orm/sql'
import * as Y from 'yjs'
import type { UserId } from './ids.ts'
import { parseMarkdown, writeBlocks } from '../sync/blocks.ts'
import { Document } from './entities/Document.ts'
import { DocumentUpdate } from './entities/DocumentUpdate.ts'
import { newId } from './ids.ts'

export const STARTER_TITLE = 'Welcome to Gaff'

// The document's name lives in its row, so the tour does not open with a heading that repeats it.
const TOUR = `Gaff keeps your writing in documents, on this device, in one window.

## The window

The tree on the left holds your folders and documents. A press on a document opens it in the middle, and the text you type is saved as you go. The chat on the right is where you ask an agent about the document you have open.

## Making something

A right press on a row opens its menu. A folder's menu makes a folder or a document inside it. A field opens on the name of a row, and the first keystroke replaces it.

## The agent

The gear at the end of the bar opens the page that holds an agent. A run needs four things: a name, a model, an address that starts with http:// or https://, and your own key. The key stays on this device, and Gaff never spends tokens of its own.

## Where your writing lives

Documents, folders and settings sit in one database file in the data directory. Nothing leaves this device until you share a document. This document is the one Gaff writes on a device with no documents yet, so delete it once you have your own.
`

export async function starterDocument(root: EntityManager, owner: UserId): Promise<void> {
  const em = root.fork()

  if ((await em.count(Document, {})) > 0) {
    return
  }

  const id = newId<'Document'>()
  const now = new Date()
  const body = new Y.Doc()

  writeBlocks(body, parseMarkdown(TOUR))

  em.persist(
    em.create(Document, {
      id,
      title: STARTER_TITLE,
      position: 1,
      folder: null,
      ownerId: owner,
      createdAt: now,
      updatedAt: now,
    }),
  )

  em.persist(
    em.create(DocumentUpdate, {
      document: em.getReference(Document, id),
      seq: 1,
      payload: Y.encodeStateAsUpdate(body),
      actorId: owner,
      actorKind: 'user',
      runId: null,
      createdAt: now,
    }),
  )

  body.destroy()

  await em.flush()
}
