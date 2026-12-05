import { defineConfig } from '@mikro-orm/sql'
import { ormConfig } from './src/db/config.ts'

export default defineConfig(ormConfig())
