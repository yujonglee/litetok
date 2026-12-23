import { execFile } from 'node:child_process';
import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

const run = promisify(execFile);
const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url));
const guides = path('../src/snippets/guides/');
const snapshot = await readFile(path('../../registry/public/v1/latest.json'));
const { version } = JSON.parse(snapshot.toString()) as { version: number };

/** What each guide snippet prints in both languages. Training can change a text count. */
const output: Record<string, { online: RegExp; offline: RegExp }> = {
  'count-media': { online: /^910\n1500\n6000\n9000\n$/, offline: /^910\n1500\n6000\n9000\n$/ },
  'custom-model': { online: /^\d+\n$/, offline: /^\d+\n$/ },
  'estimate-framing': { online: /^15 16 31\n$/, offline: /^15 16 31\n$/ },
  'estimate-text': { online: /^\d+ o200k_base null\n$/, offline: /^\d+ o200k_base null\n$/ },
  'fetch-registry': {
    online: new RegExp(`^${version}\\n\\d+\\n$`),
    offline: /^Using bundled data: .*OFFLINE is set\nnull\n\d+\n$/,
  },
  'pin-registry': { online: new RegExp(`^${version}\\n$`), offline: /STOPDIVIDINGBYFOUR_OFFLINE is set/ },
};

let directory: string;
let registry: Server;
let environment: NodeJS.ProcessEnv;

beforeAll(async () => {
  directory = await mkdtemp(join(tmpdir(), 'docs-guides-'));
  const dist = path('../../../bindings/python/dist/');
  const [wheel, ...others] = (await readdir(dist)).filter((file) => file.endsWith('.whl'));
  expect(others).toEqual([]);
  const site = join(directory, 'site');
  await run('python', ['-I', '-m', 'zipfile', '-e', join(dist, wheel!), site]);

  registry = createServer((request, response) => {
    response.statusCode = request.url === '/v1/latest.json' ? 200 : 404;
    response.end(response.statusCode === 200 ? snapshot : undefined);
  });
  await new Promise<void>((resolve) => registry.listen(0, '127.0.0.1', resolve));
  const { port } = registry.address() as AddressInfo;
  environment = {
    ...process.env,
    PYTHONPATH: site,
    STOPDIVIDINGBYFOUR_REGISTRY_URL: `http://127.0.0.1:${port}/v1`,
    // Nx asks for colors, which Node adds to logged numbers.
    FORCE_COLOR: '0',
  };
});

afterAll(async () => {
  registry?.close();
  await rm(directory, { recursive: true, force: true });
});

describe.each([
  { language: 'Python', command: 'python', extension: '.py' },
  { language: 'TypeScript', command: process.execPath, extension: '.ts' },
])('$language guides', ({ command, extension }) => {
  /** Everything a snippet prints, with Python's `None` as `null`. */
  async function print(name: string, offline: string) {
    const cwd = await mkdtemp(join(directory, 'run-'));
    const env = { ...environment, STOPDIVIDINGBYFOUR_OFFLINE: offline };
    const { stdout, stderr } = await run(command, [guides + name + extension], { cwd, env }).catch(
      (error: { stdout: string; stderr: string }) => error,
    );
    return (stderr + stdout).replaceAll('None', 'null');
  }

  it('have expected output for every snippet', async () => {
    const names = (await readdir(guides)).filter((file) => file.endsWith(extension));
    expect(names.map((name) => name.slice(0, -extension.length)).toSorted()).toEqual(Object.keys(output).toSorted());
  });

  it.each(Object.entries(output))('%s runs against the registry', async (name, { online }) => {
    expect(await print(name, '')).toMatch(online);
  });

  it.each(Object.entries(output))('%s behaves as documented offline', async (name, { offline }) => {
    expect(await print(name, '1')).toMatch(offline);
  });
});
