// Builds `bindings/wasm`, optimizes the module with Binaryen and writes it beside this file, as
// `stopdividingbyfour.wasm` and as the base64 string `wasm.js` instantiates.

import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

import binaryen from 'binaryen'

const here = (path) => fileURLToPath(new URL(path, import.meta.url))
const target = 'wasm32-unknown-unknown'
const targetDir = process.env.CARGO_TARGET_DIR ?? here('../../target')

execFileSync('cargo', ['build', '--locked', '-p', 'stopdividingbyfour-wasm', '--profile', 'wasm', '--target', target], {
  cwd: here('../..'),
  stdio: 'inherit',
  // Set here so the estimator's SIMD scan is compiled in whatever the caller's RUSTFLAGS are.
  env: { ...process.env, RUSTFLAGS: '-C target-feature=+simd128' },
})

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
writeFileSync(here('wasm-bytes.js'), `export default '${optimized.toString('base64')}'\n`)
