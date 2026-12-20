import assert from 'node:assert/strict';
import { test } from 'node:test';
import { javascriptKernel } from './javascript.ts';
import { mockFetch } from './mock-fetch.ts';

const lengths = 'https://api.example.com/v1/lengths';

const fetch = mockFetch({
  [`POST ${lengths}`]: async (request) => Response.json({ length: (await request.text()).length }, { status: 201 }),
  [`GET ${lengths}`]: () => Response.json({ length: 0 }),
});

test('a cell that imports fetch from notebook is answered by the handler for its method and URL', async () => {
  const run = javascriptKernel({}, fetch);
  const outputs = await run(`import { fetch } from 'notebook';

const posted = await fetch('${lengths}', { method: 'POST', body: 'Hello' });
const got = await fetch(new Request('${lengths}'));
[posted.status, (await posted.json()).length, got.status, (await got.json()).length];`);
  assert.deepEqual(outputs, [{ kind: 'result', text: '[201, 5, 200, 0]' }]);
});

test('a request with no handler fails without reaching the network', async () => {
  await assert.rejects(fetch(lengths, { method: 'PUT', body: 'Hello' }), TypeError);
  await assert.rejects(fetch(`${lengths}/1`), TypeError);
  await assert.rejects(fetch('https://api.example.com/v1/toString'), TypeError);
});

test('a kernel made without a fetch has none to import', async () => {
  const outputs = await javascriptKernel({})(`import { fetch } from 'notebook';`);
  assert.deepEqual(
    outputs.map((output) => output.kind),
    ['error'],
  );
  const postOutputs = await javascriptKernel({})(`import { postJson } from 'notebook';`);
  assert.deepEqual(
    postOutputs.map((output) => output.kind),
    ['error'],
  );
});

test('postJson posts JSON through the configured fetch router', async () => {
  const run = javascriptKernel({ fetch });
  const outputs = await run(`import { postJson } from 'notebook';
const res = await postJson('${lengths}', { hello: 'world' });
res.length;`);
  assert.deepEqual(outputs, [{ kind: 'result', text: String(JSON.stringify({ hello: 'world' }).length) }]);
});
