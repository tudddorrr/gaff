import { Migration } from '@mikro-orm/migrations'

export class DropExternalResource extends Migration {
  override name = 'DropExternalResource'

  override up(): void | Promise<void> {
    this.addSql(`drop table if exists \`external_resource\`;`)
  }

  override down(): void | Promise<void> {
    this.addSql(
      `create table \`external_resource\` (\`body\` text not null, \`external_id\` text not null, \`fetched_at\` datetime not null, \`id\` text not null primary key, \`owner_id\` text not null, \`raw\` json null, \`source\` text not null, \`title\` text not null);`,
    )
    this.addSql(
      `create unique index \`external_resource_owner_id_source_external_id_unique\` on \`external_resource\` (\`owner_id\`, \`source\`, \`external_id\`);`,
    )
  }
}
