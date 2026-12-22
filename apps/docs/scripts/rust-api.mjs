// Maps every public Rust name to its rustdoc page, so the guides can only link to pages that exist.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const workspace = fileURLToPath(new URL('../../..', import.meta.url));
const crates = { stopdividingbyfour: '', 'stopdividingbyfour-providers': 'providers::' };

execFileSync(
  'cargo',
  [
    'doc',
    '--locked',
    '--no-deps',
    '--target-dir',
    'target/api-docs',
    ...Object.keys(crates).flatMap((name) => ['-p', name]),
    '--features',
    'stopdividingbyfour/fetch',
  ],
  { cwd: workspace, stdio: 'inherit' },
);

const pages = {};
for (const [name, prefix] of Object.entries(crates)) {
  const library = name.replaceAll('-', '_');
  const directory = `${workspace}target/api-docs/doc/${library}/`;
  for (const file of readdirSync(directory).toSorted()) {
    const symbol = /^(?:struct|enum|trait|type|fn|constant)\.(\w+)\.html$/.exec(file)?.[1];
    if (!symbol) continue;
    const page = `https://docs.rs/${name}/latest/${library}/${file}`;
    pages[prefix + symbol] = page;
    const html = readFileSync(directory + file, 'utf8');
    for (const [, id, member] of html.matchAll(/ id="((?:method|structfield|variant)\.(\w+))"/g)) {
      pages[`${prefix}${symbol}::${member}`] ??= `${page}#${id}`;
    }
  }
}
writeFileSync(new URL('../data/rust-api.json', import.meta.url), JSON.stringify(pages, null, 2) + '\n');
