import { Migration } from '@mikro-orm/migrations'

export class ConnectorValues extends Migration {
  override name = 'ConnectorValues'

  override up(): void | Promise<void> {
    // A service declares its own fields, so the row holds a map. The two Trello columns it carried
    // become that map, and a connector a person already saved keeps its key and token.
    this.addSql(`pragma foreign_keys = off;`)
    this.addSql(
      `create table \`connector__temp_alter\` (\`id\` text not null primary key, \`owner_id\` text not null, \`source\` text not null, \`name\` text not null, \`values\` json not null, \`created_at\` datetime not null);`,
    )
    this.addSql(
      `insert into \`connector__temp_alter\` select \`id\`, \`owner_id\`, \`source\`, \`name\`, json_object('key', \`key\`, 'token', \`token\`), \`created_at\` from \`connector\`;`,
    )
    this.addSql(`drop table \`connector\`;`)
    this.addSql(`alter table \`connector__temp_alter\` rename to \`connector\`;`)
    this.addSql(`pragma foreign_keys = on;`)
  }

  override down(): void | Promise<void> {
    this.addSql(`pragma foreign_keys = off;`)
    this.addSql(
      `create table \`connector__temp_alter\` (\`id\` text not null primary key, \`owner_id\` text not null, \`source\` text not null, \`name\` text not null, \`key\` text not null, \`token\` text not null, \`created_at\` datetime not null);`,
    )
    this.addSql(
      `insert into \`connector__temp_alter\` select \`id\`, \`owner_id\`, \`source\`, \`name\`, coalesce(json_extract(\`values\`, '$.key'), ''), coalesce(json_extract(\`values\`, '$.token'), ''), \`created_at\` from \`connector\`;`,
    )
    this.addSql(`drop table \`connector\`;`)
    this.addSql(`alter table \`connector__temp_alter\` rename to \`connector\`;`)
    this.addSql(`pragma foreign_keys = on;`)
  }
}
