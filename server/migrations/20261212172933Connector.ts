import { Migration } from '@mikro-orm/migrations'

export class Connector extends Migration {
  override name = 'Connector'

  override up(): void | Promise<void> {
    this.addSql(
      `create table \`connector\` (\`id\` text not null primary key, \`owner_id\` text not null, \`source\` text not null, \`name\` text not null, \`key\` text not null, \`token\` text not null, \`created_at\` datetime not null);`,
    )

    this.addSql(`pragma foreign_keys = off;`)
    this.addSql(
      `create table \`document__temp_alter\` (\`id\` text not null primary key, \`title\` text not null, \`position\` double not null, \`folder_id\` text null, \`owner_id\` text not null, \`created_at\` datetime not null, \`updated_at\` datetime not null, \`shared_at\` datetime null, \`synced_at\` datetime null, constraint \`document_folder_id_foreign\` foreign key (\`folder_id\`) references \`folder\` (\`id\`) on delete set null);`,
    )
    this.addSql(
      `insert into \`document__temp_alter\` select \`id\`, \`title\`, \`position\`, \`folder_id\`, \`owner_id\`, \`created_at\`, \`updated_at\`, \`shared_at\`, \`synced_at\` from \`document\`;`,
    )
    this.addSql(`drop table \`document\`;`)
    this.addSql(`alter table \`document__temp_alter\` rename to \`document\`;`)
    this.addSql(`create index \`document_folder_id_index\` on \`document\` (\`folder_id\`);`)
    this.addSql(`create index \`document_owner_id_index\` on \`document\` (\`owner_id\`);`)
    this.addSql(`pragma foreign_keys = on;`)
  }

  override down(): void | Promise<void> {
    this.addSql(`drop table if exists \`connector\`;`)

    this.addSql(`pragma foreign_keys = off;`)
    this.addSql(
      `create table \`document__temp_alter\` (\`created_at\` datetime not null, \`folder_id\` text null, \`id\` text not null primary key, \`owner_id\` text not null, \`position\` double not null default 0, \`shared_at\` datetime null, \`synced_at\` datetime null, \`title\` text not null, \`updated_at\` datetime not null, constraint \`document_folder_id_foreign\` foreign key (\`folder_id\`) references \`folder\` (\`id\`) on delete set null);`,
    )
    this.addSql(
      `insert into \`document__temp_alter\` select \`created_at\`, \`folder_id\`, \`id\`, \`owner_id\`, \`position\`, \`shared_at\`, \`synced_at\`, \`title\`, \`updated_at\` from \`document\`;`,
    )
    this.addSql(`drop table \`document\`;`)
    this.addSql(`alter table \`document__temp_alter\` rename to \`document\`;`)
    this.addSql(`create index \`document_folder_id_index\` on \`document\` (\`folder_id\`);`)
    this.addSql(`create index \`document_owner_id_index\` on \`document\` (\`owner_id\`);`)
    this.addSql(`pragma foreign_keys = on;`)
  }
}
