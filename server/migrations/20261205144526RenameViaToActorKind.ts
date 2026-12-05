import { Migration } from '@mikro-orm/migrations'

export class RenameViaToActorKind extends Migration {
  override name = 'RenameViaToActorKind'

  override up(): void | Promise<void> {
    this.addSql(`alter table \`activity\` rename column \`via\` to \`actor_kind\`;`)

    this.addSql(`alter table \`document_update\` rename column \`via\` to \`actor_kind\`;`)
  }

  override down(): void | Promise<void> {
    this.addSql(`alter table \`activity\` rename column \`actor_kind\` to \`via\`;`)

    this.addSql(`alter table \`document_update\` rename column \`actor_kind\` to \`via\`;`)
  }
}
