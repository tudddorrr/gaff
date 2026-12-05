import { Migration } from '@mikro-orm/migrations'

export class Initial extends Migration {
  override name = 'Initial'

  override up(): void | Promise<void> {
    this.addSql(
      `create table \`activity\` (\`id\` integer not null primary key autoincrement, \`scope_id\` text not null, \`actor_id\` text not null, \`via\` text not null, \`action\` text not null, \`target_type\` text not null, \`target_id\` text not null, \`at\` datetime not null, \`data\` json null);`,
    )
    this.addSql(
      `create index \`activity_scope_id_at_index\` on \`activity\` (\`scope_id\`, \`at\`);`,
    )

    this.addSql(
      `create table \`agent_profile\` (\`user_id\` text not null primary key, \`display_name\` text not null, \`instructions\` text null, \`model\` text not null, \`base_url\` text null, \`key_enc\` text null, \`created_at\` datetime not null, \`updated_at\` datetime not null);`,
    )

    this.addSql(
      `create table \`external_resource\` (\`id\` text not null primary key, \`owner_id\` text not null, \`source\` text not null, \`external_id\` text not null, \`title\` text not null, \`body\` text not null, \`raw\` json null, \`fetched_at\` datetime not null);`,
    )
    this.addSql(
      `create unique index \`external_resource_owner_id_source_external_id_unique\` on \`external_resource\` (\`owner_id\`, \`source\`, \`external_id\`);`,
    )

    this.addSql(
      `create table \`folder\` (\`id\` text not null primary key, \`parent_id\` text null, \`name\` text not null, \`position\` integer not null, \`owner_id\` text not null, \`created_at\` datetime not null, constraint \`folder_parent_id_foreign\` foreign key (\`parent_id\`) references \`folder\` (\`id\`) on delete set null);`,
    )
    this.addSql(`create index \`folder_parent_id_index\` on \`folder\` (\`parent_id\`);`)

    this.addSql(
      `create table \`document\` (\`id\` text not null primary key, \`title\` text not null, \`folder_id\` text null, \`owner_id\` text not null, \`created_at\` datetime not null, \`updated_at\` datetime not null, \`shared_at\` datetime null, \`synced_at\` datetime null, constraint \`document_folder_id_foreign\` foreign key (\`folder_id\`) references \`folder\` (\`id\`) on delete set null);`,
    )
    this.addSql(`create index \`document_folder_id_index\` on \`document\` (\`folder_id\`);`)
    this.addSql(`create index \`document_owner_id_index\` on \`document\` (\`owner_id\`);`)

    this.addSql(
      `create table \`document_update\` (\`id\` integer not null primary key autoincrement, \`document_id\` text not null, \`seq\` integer not null, \`payload\` blob not null, \`actor_id\` text not null, \`via\` text not null, \`run_id\` text null, \`created_at\` datetime not null, constraint \`document_update_document_id_foreign\` foreign key (\`document_id\`) references \`document\` (\`id\`) on delete cascade);`,
    )
    this.addSql(
      `create index \`document_update_document_id_index\` on \`document_update\` (\`document_id\`);`,
    )
    this.addSql(
      `create unique index \`document_update_document_id_seq_unique\` on \`document_update\` (\`document_id\`, \`seq\`);`,
    )

    this.addSql(
      `create table \`comment\` (\`id\` text not null primary key, \`document_id\` text not null, \`author_id\` text not null, \`anchor\` blob not null, \`body\` text not null, \`resolved_at\` datetime null, \`created_at\` datetime not null, constraint \`comment_document_id_foreign\` foreign key (\`document_id\`) references \`document\` (\`id\`) on delete cascade);`,
    )
    this.addSql(`create index \`comment_document_id_index\` on \`comment\` (\`document_id\`);`)

    this.addSql(
      `create table \`agent_edit_source\` (\`id\` text not null primary key, \`document_id\` text not null, \`owner_id\` text not null, \`edit_id\` text not null, \`anchor\` blob not null, \`summary\` text null, \`created_at\` datetime not null, constraint \`agent_edit_source_document_id_foreign\` foreign key (\`document_id\`) references \`document\` (\`id\`) on delete cascade);`,
    )
    this.addSql(
      `create index \`agent_edit_source_document_id_index\` on \`agent_edit_source\` (\`document_id\`);`,
    )
    this.addSql(
      `create index \`agent_edit_source_document_id_edit_id_index\` on \`agent_edit_source\` (\`document_id\`, \`edit_id\`);`,
    )

    this.addSql(
      `create table \`agent_edit_ref\` (\`id\` integer not null primary key autoincrement, \`edit_source_id\` text not null, \`source\` text not null, \`external_id\` text not null, constraint \`agent_edit_ref_edit_source_id_foreign\` foreign key (\`edit_source_id\`) references \`agent_edit_source\` (\`id\`) on delete cascade);`,
    )
    this.addSql(
      `create index \`agent_edit_ref_edit_source_id_index\` on \`agent_edit_ref\` (\`edit_source_id\`);`,
    )
    this.addSql(
      `create index \`agent_edit_ref_source_external_id_index\` on \`agent_edit_ref\` (\`source\`, \`external_id\`);`,
    )
    this.addSql(
      `create unique index \`agent_edit_ref_edit_source_id_source_external_id_unique\` on \`agent_edit_ref\` (\`edit_source_id\`, \`source\`, \`external_id\`);`,
    )

    this.addSql(
      `create table \`user\` (\`id\` text not null primary key, \`username\` text null, \`display_name\` text not null, \`pw_hash\` text null, \`provider\` text null, \`subject\` text null, \`created_at\` datetime not null);`,
    )
    this.addSql(`create unique index \`user_username_unique\` on \`user\` (\`username\`);`)
  }
}
