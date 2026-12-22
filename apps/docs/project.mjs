import { readFileSync } from 'node:fs';

const manifest = JSON.parse(readFileSync(new URL('../../bindings/node/package.json', import.meta.url), 'utf8'));
export const packageName = manifest.name;
export const repository = manifest.repository.slice('github:'.length);
export const workerName = 'stopdividingbyfour';
export const site = 'https://stopdividingbyfour.com';
/** Set this once the crates are published. It turns on every link to the Rust reference. */
export const rustDocsLive = false;
