import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { currentSnapshot, published, publishedVersions, readSnapshot } from './registry.ts';

mkdirSync(published, { recursive: true });
const snapshot = currentSnapshot();
const last = publishedVersions().at(-1) ?? 0;
const version = last && readSnapshot(`${last}.json`) === snapshot(last) ? last : last + 1;
const json = snapshot(version);
if (version !== last) writeFileSync(join(published, `${version}.json`), json, { flag: 'wx' });
writeFileSync(join(published, 'latest.json'), json);
console.log(`latest is version ${version}`);
