import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { currentModels, published, publishedVersions, readSnapshot, snapshotSchema } from './registry.ts';

const models = currentModels();
const last = publishedVersions().at(-1) ?? 0;
if (last > 0 && isDeepStrictEqual(readSnapshot(`${last}.json`).models, models)) {
  console.log(`version ${last} is up to date`);
} else {
  const version = last + 1;
  const json = `${JSON.stringify(snapshotSchema.parse({ version, models }), null, 2)}\n`;
  for (const name of [version, 'latest']) writeFileSync(join(published, `${name}.json`), json);
  console.log(`wrote version ${version}`);
}
