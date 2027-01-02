import cloudflare from '@cloudflare/oxlint-config'
import { defineConfig } from 'oxlint'

export default defineConfig({
  extends: [cloudflare],
  env: cloudflare.env,
  ignorePatterns: cloudflare.ignorePatterns,
  jsPlugins: ['./oxlint-plugin.js'],
  rules: {
    curly: ['error', 'all'],
    'gaff/object-params': 'error',
    'no-restricted-imports': [
      'error',
      {
        patterns: [
          {
            group: ['@mikro-orm/core'],
            message:
              'Import from @mikro-orm/sql, the driver in use, so ORM types match the driver.',
          },
        ],
      },
    ],
  },
})
