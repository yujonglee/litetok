import { readFileSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import { dirname, resolve } from 'node:path';

// Astro prerenders from a bundle under dist, so resolve from the docs package root.
const docsRoot = dirname(findPackageJSON('./', import.meta.url));
const manifest = JSON.parse(readFileSync(resolve(docsRoot, '../bindings/node/package.json'), 'utf8'));
export const packageName = manifest.name;
export const repository = manifest.repository.slice('github:'.length);
export const [owner, repo] = repository.split('/');
export const site = `https://${owner}.github.io`;
export const pagesUrl = `${site}/${repo}/`;
