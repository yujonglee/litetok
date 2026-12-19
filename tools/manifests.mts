import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parse, TomlDate, type TomlTable, type TomlValue } from 'smol-toml'
import { crates, platforms, stable } from '../.github/scripts/catalog.mts'

export const loader = 'bindings/node/native.js'
export const files = ['Cargo.toml', 'Cargo.lock', 'bindings/node/package.json', 'bindings/node/package-lock.json', loader]

export function table(value: TomlValue | undefined): TomlTable {
  assert(value && typeof value === 'object' && !Array.isArray(value) && !(value instanceof TomlDate))
  return value
}

export function manifests(root = '.') {
  const read = (file: string) => readFileSync(join(root, file), 'utf8')
  const source = read('Cargo.toml')
  const cargo = parse(source)
  const workspace = table(cargo.workspace)
  const pkg = table(workspace.package)
  const version = pkg.version
  stable(version)
  const deps = table(workspace.dependencies)
  for (const name of crates) assert.equal(table(deps[name]).version, '=' + version, 'Unexpected workspace pin for ' + name)

  const node = JSON.parse(read('bindings/node/package.json'))
  assert(node.name === 'litetok' && node.version === version, 'npm and Cargo versions must match')
  assert.deepEqual(node.napi.targets.toSorted(), platforms.map(p => p.triple).sort(), 'Unexpected native targets')
  const lock = JSON.parse(read('bindings/node/package-lock.json'))
  assert.equal(lock.version, version)
  assert.equal(lock.packages[''].version, version)
  const python = table(parse(read('bindings/python/pyproject.toml')).project)
  assert.equal(python.name, 'litetok')
  assert(Array.isArray(python.dynamic) && python.dynamic.includes('version'), 'Python must inherit the Cargo version')
  const binding = read(loader)
  const versions = [...binding.matchAll(/bindingPackageVersion !== '([^']+)'/g)]
  assert(versions.length && versions.every(match => match[1] === version), 'Regenerate the native loader before releasing')
  return { version, source, cargo, pkg, deps, node, binding }
}
