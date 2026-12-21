import { appendFile } from 'node:fs/promises';
import alchemy from 'alchemy';
import { D1Database } from 'alchemy/cloudflare';
import { D1StateStore, FileSystemStateStore } from 'alchemy/state';

const local = !process.argv.includes('--production');
const app = await alchemy('litetok', {
  stage: local ? 'local' : 'production',
  local,
  stateStore: (scope) =>
    local ? new FileSystemStateStore(scope) : new D1StateStore(scope, { databaseName: 'litetok-alchemy-state' }),
});

const shares = await D1Database('shares', {
  name: 'litetok-shares',
  adopt: true,
  delete: false,
  migrationsDir: './docs/migrations',
});
await app.finalize();

if (!local && process.env.GITHUB_ENV) {
  await appendFile(process.env.GITHUB_ENV, `SHARES_DATABASE_ID=${shares.id}\n`);
}
