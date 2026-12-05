import { defineEntity, p } from '@mikro-orm/sql'
import type { UserId } from '../ids.ts'

export const UserSchema = defineEntity({
  name: 'User',
  properties: {
    id: p.string().primary(),
    username: p.string().nullable().unique(),
    displayName: p.string(),
    pwHash: p.text().nullable(),
    provider: p.string().nullable(),
    subject: p.string().nullable(),
    createdAt: p.datetime(),
  },
})

export class User extends UserSchema.class {
  declare id: UserId
}
UserSchema.setClass(User)
