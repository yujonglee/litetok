// Builds `bindings/wasm`, optimizes the module with Binaryen and writes it beside this file, as
// `stopdividingbyfour.wasm` and as the base64 string `wasm.js` instantiates.

import { execFileSync } from 'node:child_process'
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

import binaryen from 'binaryen'

const here = (path) => fileURLToPath(new URL(path, import.meta.url))
const target = 'wasm32-unknown-unknown'
const targetDir = process.env.CARGO_TARGET_DIR ?? here('../../target')

function build(packageName, { json = false } = {}) {
  const args = ['build', '--locked', '-p', packageName, '--profile', 'wasm', '--target', target]
  if (json) args.push('--message-format=json-render-diagnostics')
  return execFileSync('cargo', args, {
    cwd: here('../..'),
    stdio: json ? ['ignore', 'pipe', 'inherit'] : 'inherit',
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
    // Set here so the estimator's SIMD scan is compiled in whatever the caller's RUSTFLAGS are.
    env: { ...process.env, RUSTFLAGS: '-C target-feature=+simd128' },
  })
}

// Cargo reports the matching build-script output even on a cache hit.
const messages = build('stopdividingbyfour-wasm', { json: true })
const runtime = messages
  .trim()
  .split('\n')
  .map((line) => JSON.parse(line))
  .find((event) => event.reason === 'build-script-executed' && event.package_id.includes('stopdividingbyfour-runtime'))
if (!runtime) throw new Error('missing runtime build output')
copyFileSync(`${runtime.out_dir}/snapshot.json`, here('catalog-snapshot.json'))

// What `wasm-opt -O3` does. The features are the ones rustc emits for this target with
// `+simd128`; naming them keeps the optimizer from using any other.
const { Features } = binaryen
const module = binaryen.readBinary(readFileSync(`${targetDir}/${target}/wasm/stopdividingbyfour_wasm.wasm`))
module.setFeatures(
  Features.SIMD128 |
    Features.BulkMemory |
    Features.BulkMemoryOpt |
    Features.SignExt |
    Features.NontrappingFPToInt |
    Features.MutableGlobals,
)
if (!module.validate()) throw new Error('the built module is not valid for the features named in build-wasm.js')
binaryen.setOptimizeLevel(3)
binaryen.setShrinkLevel(0)
module.optimize()
const optimized = Buffer.from(module.emitBinary())
module.dispose()

writeFileSync(here('stopdividingbyfour.wasm'), optimized)
// Separate Cargo invocations keep std and its allocator out of the original ABI.
build('stopdividingbyfour-registry-wasm')
const registry = readFileSync(`${targetDir}/${target}/wasm/stopdividingbyfour_registry_wasm.wasm`)
writeFileSync(here('registry.wasm'), registry)
writeFileSync(here('wasm-bytes.js'), `export default '${optimized.toString('base64')}'\n`)
// Only the provider entry imports this file. Defer materializing the string until binding a snapshot.
writeFileSync(
  here('registry-bytes.js'),
  `export function registryBytes() { return '${registry.toString('base64')}' }\n`,
)
