import { Migration } from '@mikro-orm/migrations'

export class Agents extends Migration {
  override name = 'Agents'

  override up(): void | Promise<void> {
    this.addSql(
      `create table \`agent\` (\`id\` text not null primary key, \`owner_id\` text not null, \`provider\` text not null, \`name\` text not null, \`instructions\` text null, \`model\` text not null, \`effort\` text null, \`key_enc\` text null, \`created_at\` datetime not null, \`updated_at\` datetime not null);`,
    )

    // The one profile a device held becomes its first agent, so a saved key and instructions
    // survive. The id is made here because the row carried its owner as its key.
    this.addSql(
      `insert into \`agent\` (\`id\`, \`owner_id\`, \`provider\`, \`name\`, \`instructions\`, \`model\`, \`effort\`, \`key_enc\`, \`created_at\`, \`updated_at\`) select lower(hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' || substr(hex(randomblob(2)), 2) || '-' || substr(hex(randomblob(2)), 1, 4) || '-' || hex(randomblob(6))), \`user_id\`, 'opencode-go', \`display_name\`, \`instructions\`, \`model\`, null, \`key_enc\`, \`created_at\`, \`updated_at\` from \`agent_profile\`;`,
    )

    this.addSql(`drop table if exists \`agent_profile\`;`)
  }

  override down(): void | Promise<void> {
    this.addSql(
      `create table \`agent_profile\` (\`base_url\` text null, \`created_at\` datetime not null, \`display_name\` text not null, \`instructions\` text null, \`key_enc\` text null, \`model\` text not null, \`updated_at\` datetime not null, \`user_id\` text not null primary key);`,
    )

    // The table held one row per person, so the oldest agent of each is the one that comes back.
    this.addSql(
      `insert into \`agent_profile\` select null, \`created_at\`, \`name\`, \`instructions\`, \`key_enc\`, \`model\`, \`updated_at\`, \`owner_id\` from \`agent\` group by \`owner_id\` order by \`created_at\`;`,
    )

    this.addSql(`drop table if exists \`agent\`;`)
  }
}
