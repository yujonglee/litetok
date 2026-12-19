import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parse } from 'smol-toml'
import { z } from 'zod'
import { type Crate, crates, platforms, Version } from './catalog.mts'

export const loader = 'bindings/node/native.js'
export const files = ['Cargo.toml', 'Cargo.lock', 'bindings/node/package.json', 'bindings/node/package-lock.json', loader]

const Cargo = z.looseObject({
  workspace: z.looseObject({
    package: z.looseObject({ version: Version }),
    dependencies: z.record(z.string(), z.union([z.string(), z.looseObject({ version: z.string().optional() })])),
  }),
})
const Node = z.looseObject({
  name: z.literal('litetok'),
  version: Version,
  napi: z.looseObject({ targets: z.array(z.string()) }),
})
const NodeLock = z.object({ version: Version, packages: z.object({ '': z.object({ version: Version }) }) })
const Python = z.object({
  project: z.object({
    name: z.literal('litetok'),
    dynamic: z.array(z.string()).refine(fields => fields.includes('version'), 'Python must inherit the Cargo version'),
  }),
})

export function pin(cargo: z.infer<typeof Cargo>, name: Crate) {
  const dependency = cargo.workspace.dependencies[name]
  assert(typeof dependency === 'object', 'Expected a workspace pin for ' + name)
  return dependency
}

export function manifests(root = '.') {
  const read = (file: string) => readFileSync(join(root, file), 'utf8')
  const source = read('Cargo.toml')
  const cargo = Cargo.parse(parse(source))
  const { version } = cargo.workspace.package
  for (const name of crates) assert.equal(pin(cargo, name).version, '=' + version, 'Unexpected workspace pin for ' + name)

  const node = Node.parse(JSON.parse(read('bindings/node/package.json')))
  assert.equal(node.version, version, 'npm and Cargo versions must match')
  assert.deepEqual(node.napi.targets.toSorted(), platforms.map(p => p.triple).sort(), 'Unexpected native targets')
  const lock = NodeLock.parse(JSON.parse(read('bindings/node/package-lock.json')))
  assert.equal(lock.version, version)
  assert.equal(lock.packages[''].version, version)
  Python.parse(parse(read('bindings/python/pyproject.toml')))
  const binding = read(loader)
  const versions = [...binding.matchAll(/bindingPackageVersion !== '([^']+)'/g)]
  assert(versions.length && versions.every(match => match[1] === version), 'Regenerate the native loader before releasing')
  return { version, source, cargo, node, binding }
}
