import { Migration } from '@mikro-orm/migrations'

export class AgentEditRegion extends Migration {
  override name = 'AgentEditRegion'

  override up(): void | Promise<void> {
    this.addSql(`drop index \`agent_edit_source_document_id_edit_id_index\`;`)
    this.addSql(`alter table \`agent_edit_source\` rename column \`edit_id\` to \`region_id\`;`)
    this.addSql(
      `create index \`agent_edit_source_document_id_region_id_index\` on \`agent_edit_source\` (\`document_id\`, \`region_id\`);`,
    )
  }

  override down(): void | Promise<void> {
    this.addSql(`drop index \`agent_edit_source_document_id_region_id_index\`;`)
    this.addSql(`alter table \`agent_edit_source\` rename column \`region_id\` to \`edit_id\`;`)
    this.addSql(
      `create index \`agent_edit_source_document_id_edit_id_index\` on \`agent_edit_source\` (\`document_id\`, \`edit_id\`);`,
    )
  }
}
