import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import { z } from 'zod'
import {
  names,
  nativeBinary,
  nativeNames,
  packageName,
  type PackageName,
  Platform,
  Version,
  wasmFile,
} from './catalog.mts'

const targetPath = z.string().startsWith('./')
const conditions = z.record(z.string(), targetPath)
const Package = z.discriminatedUnion('name', [
  z.object({
    name: z.literal(packageName),
    version: Version,
    optionalDependencies: z.record(z.string(), z.string()),
    exports: z
      .object({ './node': z.object({ default: z.string().regex(/^\.\/[\w-]+\.js$/) }).catchall(targetPath) })
      .catchall(conditions),
  }),
  z.object({ name: z.literal(nativeNames), version: Version, main: z.string() }),
])

export const runtimeModules = [
  'core.js',
  'core.workerd.js',
  'glue.js',
  'models.js',
  'providers.js',
  'providers.workerd.js',
  'registry-bytes.js',
  'registry.js',
  'requests.js',
  'utf8.js',
  'wasm-registry.js',
  'wasm.workerd.js',
]

export function verify(file: string, name: PackageName, version: Version) {
  const tar = (...args: string[]) => execFileSync('tar', args, { encoding: 'utf8' })
  const pkg = Package.parse(JSON.parse(tar('-xOf', file, 'package/package.json')))
  const files = tar('-tf', file).split(/\r?\n/)
  assert.equal(pkg.name, name)
  assert.equal(pkg.version, version)
  assert(files.includes('package/LICENSE'), 'Missing LICENSE in ' + name)
  if (pkg.name === packageName) {
    assert.deepEqual(pkg.optionalDependencies, Object.fromEntries(nativeNames.map((n) => [n, version])))
    const targets = Object.values(pkg.exports).flatMap((entry) => Object.values(entry).map((path) => path.slice(2)))
    for (const entry of [wasmFile, 'registry.wasm', 'wasm-bytes.js', 'native.js', ...targets]) {
      assert(files.includes('package/' + entry), entry)
    }
    for (const module of runtimeModules) {
      assert(files.includes('package/' + module), module)
    }
    assert(!files.some((f) => f.endsWith('.node')))
  } else {
    const target = Platform.parse(pkg.name.slice(packageName.length + 1))
    assert.equal(pkg.main, nativeBinary(target))
    assert(files.includes('package/' + pkg.main))
  }
}

export function verifiedTarballs(directory: string, version: Version) {
  const packages = names.map((name) => ({ name, file: resolve(directory, name + '-' + version + '.tgz') }))
  for (const { name, file } of packages) verify(file, name, version)
  return packages
}
