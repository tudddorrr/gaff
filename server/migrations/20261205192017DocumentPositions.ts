import { Migration } from '@mikro-orm/migrations'

export class DocumentPositions extends Migration {
  override name = 'DocumentPositions'

  override up(): void | Promise<void> {
    this.addSql(`pragma foreign_keys = off;`)
    this.addSql(
      `create table \`folder__temp_alter\` (\`id\` text not null primary key, \`parent_id\` text null, \`name\` text not null, \`position\` double not null, \`owner_id\` text not null, \`created_at\` datetime not null, constraint \`folder_parent_id_foreign\` foreign key (\`parent_id\`) references \`folder\` (\`id\`) on delete set null);`,
    )
    this.addSql(
      `insert into \`folder__temp_alter\` select \`id\`, \`parent_id\`, \`name\`, \`position\`, \`owner_id\`, \`created_at\` from \`folder\`;`,
    )
    this.addSql(`drop table \`folder\`;`)
    this.addSql(`alter table \`folder__temp_alter\` rename to \`folder\`;`)
    this.addSql(`create index \`folder_parent_id_index\` on \`folder\` (\`parent_id\`);`)
    this.addSql(`pragma foreign_keys = on;`)

    this.addSql(`alter table \`document\` add column \`position\` double not null default 0;`)
  }

  override down(): void | Promise<void> {
    this.addSql(`alter table \`document\` drop column \`position\`;`)

    this.addSql(`pragma foreign_keys = off;`)
    this.addSql(
      `create table \`folder__temp_alter\` (\`created_at\` datetime not null, \`id\` text not null primary key, \`name\` text not null, \`owner_id\` text not null, \`parent_id\` text null, \`position\` integer not null, constraint \`folder_parent_id_foreign\` foreign key (\`parent_id\`) references \`folder\` (\`id\`) on delete set null);`,
    )
    this.addSql(
      `insert into \`folder__temp_alter\` select \`created_at\`, \`id\`, \`name\`, \`owner_id\`, \`parent_id\`, \`position\` from \`folder\`;`,
    )
    this.addSql(`drop table \`folder\`;`)
    this.addSql(`alter table \`folder__temp_alter\` rename to \`folder\`;`)
    this.addSql(`create index \`folder_parent_id_index\` on \`folder\` (\`parent_id\`);`)
    this.addSql(`pragma foreign_keys = on;`)
  }
}
