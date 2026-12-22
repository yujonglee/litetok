import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { extract } from './extract.ts';
import { referenceSchema } from './schema.ts';

const root = fileURLToPath(new URL('..', import.meta.url));
const binding = dirname(fileURLToPath(import.meta.resolve('stopdividingbyfour')));
const manifest = JSON.parse(await readFile(join(binding, 'package.json'), 'utf8'));

const reference = await extract(
  join(binding, manifest.exports['.'].types),
  join(root, 'tsconfig.reference.json'),
  manifest.name,
);
await mkdir(join(root, 'generated'), { recursive: true });
await writeFile(
  join(root, 'generated/reference.json'),
  JSON.stringify(referenceSchema.parse(reference), null, 2) + '\n',
);
