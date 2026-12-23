import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

const components = new URL('../components/', import.meta.url);
const diagrams = readdirSync(components, { recursive: true, encoding: 'utf8' })
  .filter((file) => file.endsWith('.tsx'))
  .map((file) => ({ file, source: readFileSync(new URL(file, components), 'utf8') }))
  .filter(({ source }) => source.includes('@stopdividingbyfour/ui/components/diagram'));

const ownStyling =
  /\btext-(?:\[|xs|sm|base|lg|xl)|\b(?:fill|stroke)-[a-z]|\b(?:fill|stroke|fontSize)=|#[0-9a-f]{3,8}\b|\b(?:oklch|rgba?|hsla?)\(/i;

test('diagrams take type sizes and colors from the shared Diagram parts', () => {
  for (const directory of ['notebook', 'reference']) {
    assert.ok(
      diagrams.some(({ file }) => file.startsWith(directory)),
      `found no diagrams in ${directory}`,
    );
  }
  for (const { file, source } of diagrams) {
    assert.equal(source.match(ownStyling)?.[0], undefined, `${file} sets its own styling; use a Diagram size or tone`);
  }
});
