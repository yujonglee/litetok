// Measure litetok package/artifact sizes (WASM, npm, Node native) and optionally fetch
// competitor registry sizes into `docs/data/size.json`.
// Pass `--ci` in GitHub Actions to measure local litetok artifacts only, write a Markdown
// summary to `$GITHUB_STEP_SUMMARY`, and check size budgets without external registry fetches.
import { execFileSync } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { arch, platform } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const nodeDir = join(root, 'bindings', 'node');
const outPath = join(root, 'docs', 'data', 'size.json');
const ciMode = process.argv.includes('--ci');

// Budgets enforced in CI to catch accidental size regressions.
const BUDGETS = {
  wasmGzipBytes: 16 * 1024,
  npmTarballBytes: 64 * 1024,
};

const NPM_COMPARISONS = [
  '@huggingface/transformers',
  'js-tiktoken',
  'tiktoken',
  'gpt-tokenizer',
  'tokenizers',
];

const PYPI_COMPARISONS = [
  'tiktoken',
  'tokenizers',
  'gigatoken',
];

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

async function fetchJson(url) {
  const res = await fetch(url, { headers: { 'User-Agent': 'litetok-size-check' } });
  if (!res.ok) throw new Error(`HTTP ${res.status} for ${url}`);
  return res.json();
}

function measureLitetok() {
  const hadWasm = existsSync(join(nodeDir, 'litetok.wasm'));
  const hadWasmBytes = existsSync(join(nodeDir, 'wasm-bytes.js'));

  try {
    execFileSync('node', ['build-wasm.js'], { cwd: nodeDir, stdio: 'inherit' });
    const wasmPath = join(nodeDir, 'litetok.wasm');
    const wasmRaw = readFileSync(wasmPath);
    const wasmBytes = wasmRaw.length;
    const wasmGzipBytes = gzipSync(wasmRaw, { level: 9 }).length;

    const packOut = execFileSync('npm', ['pack', '--dry-run', '--json'], {
      cwd: nodeDir,
      encoding: 'utf8',
      shell: process.platform === 'win32',
    });
    const [pack] = JSON.parse(packOut);

    execFileSync('cargo', ['build', '--locked', '--release', '-p', 'litetok-node'], {
      cwd: root,
      stdio: 'inherit',
    });
    const soName = platform() === 'darwin'
      ? 'liblitetok_node.dylib'
      : platform() === 'win32'
        ? 'litetok_node.dll'
        : 'liblitetok_node.so';
    const targetDir = process.env.CARGO_TARGET_DIR
      ? resolve(root, process.env.CARGO_TARGET_DIR)
      : join(root, 'target');
    const nativePath = join(targetDir, 'release', soName);
    const nativeRaw = readFileSync(nativePath);
    const nativeBytes = statSync(nativePath).size;
    const nativeGzipBytes = gzipSync(nativeRaw, { level: 9 }).length;

    return {
      version: pack.version,
      platform: `${platform()}-${arch()}`,
      wasmBytes,
      wasmGzipBytes,
      npmTarballBytes: pack.size,
      npmUnpackedBytes: pack.unpackedSize,
      nativeBytes,
      nativeGzipBytes,
    };
  } finally {
    if (!hadWasm) rmSync(join(nodeDir, 'litetok.wasm'), { force: true });
    if (!hadWasmBytes) rmSync(join(nodeDir, 'wasm-bytes.js'), { force: true });
  }
}

const litetok = measureLitetok();

if (ciMode) {
  const rows = [
    ['`litetok.wasm` (raw)', formatBytes(litetok.wasmBytes), '—'],
    ['`litetok.wasm` (gzip)', formatBytes(litetok.wasmGzipBytes), `≤ ${formatBytes(BUDGETS.wasmGzipBytes)}`],
    [`\`litetok@${litetok.version}\` npm tarball`, formatBytes(litetok.npmTarballBytes), `≤ ${formatBytes(BUDGETS.npmTarballBytes)}`],
    [`\`litetok@${litetok.version}\` npm unpacked`, formatBytes(litetok.npmUnpackedBytes), '—'],
    [`Node native addon (${litetok.platform}, raw)`, formatBytes(litetok.nativeBytes), '—'],
    [`Node native addon (${litetok.platform}, gzip)`, formatBytes(litetok.nativeGzipBytes), '—'],
  ];

  const markdown = [
    '### Package & artifact sizes',
    '',
    '| Artifact | Size | Budget |',
    '| --- | ---: | ---: |',
    ...rows.map(([label, size, budget]) => `| ${label} | ${size} | ${budget} |`),
    '',
  ].join('\n');

  console.log(markdown);
  if (process.env.GITHUB_STEP_SUMMARY) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, markdown + '\n');
  }

  const failures = [];
  if (litetok.wasmGzipBytes > BUDGETS.wasmGzipBytes) {
    failures.push(`litetok.wasm gzip (${litetok.wasmGzipBytes} B) exceeds budget (${BUDGETS.wasmGzipBytes} B)`);
  }
  if (litetok.npmTarballBytes > BUDGETS.npmTarballBytes) {
    failures.push(`npm tarball (${litetok.npmTarballBytes} B) exceeds budget (${BUDGETS.npmTarballBytes} B)`);
  }
  if (failures.length) {
    for (const f of failures) console.error(`Size budget exceeded: ${f}`);
    process.exit(1);
  }
  process.exit(0);
}

const npm = [];
for (const name of NPM_COMPARISONS) {
  const meta = await fetchJson(`https://registry.npmjs.org/${name}/latest`);
  npm.push({
    name,
    version: meta.version,
    unpackedBytes: meta.dist.unpackedSize,
    fileCount: meta.dist.fileCount,
  });
}
npm.sort((a, b) => a.unpackedBytes - b.unpackedBytes);

const pypi = [];
for (const name of PYPI_COMPARISONS) {
  const meta = await fetchJson(`https://pypi.org/pypi/${name}/json`);
  const wheels = meta.urls.filter(u => u.packagetype === 'bdist_wheel');
  const linux = wheels.find(u => u.filename.includes('manylinux') && u.filename.includes('x86_64')) ?? wheels[0];
  pypi.push({
    name,
    version: meta.info.version,
    wheelBytes: linux.size,
    filename: linux.filename,
  });
}
pypi.sort((a, b) => a.wheelBytes - b.wheelBytes);

const snapshot = {
  schemaVersion: 1,
  measuredAt: new Date().toISOString(),
  litetok,
  npm,
  pypi,
};

writeFileSync(outPath, JSON.stringify(snapshot, null, 2) + '\n');
console.log(`Wrote package size snapshot to ${outPath}`);
