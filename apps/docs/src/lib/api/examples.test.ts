import { readdir } from 'node:fs/promises';
import { test } from 'node:test';

process.env.STOPDIVIDINGBYFOUR_OFFLINE = '1';
const examples = new URL('../../examples/', import.meta.url);

for (const name of await readdir(examples)) {
  test(`run ${name} offline`, async () => {
    await import(new URL(name, examples).href);
  });
}
