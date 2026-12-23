import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parse } from 'smol-toml'
import { z } from 'zod'
import { type Crate, crates, nativeBinary, nativeName, packageName, platforms, Version, wasmFile } from './catalog.mts'

export const loader = 'bindings/node/native.js'
export const nodeManifest = 'bindings/node/package.json'
export const files = ['Cargo.toml', 'Cargo.lock', nodeManifest, loader]

const Cargo = z.looseObject({
  workspace: z.looseObject({
    package: z.looseObject({ version: Version, repository: z.string(), 'rust-version': z.string() }),
    dependencies: z.record(z.string(), z.union([z.string(), z.looseObject({ version: z.string().optional() })])),
  }),
})
const Node = z.looseObject({
  name: z.literal(packageName),
  repository: z.string().regex(/^github:[\w.-]+\/[\w.-]+$/),
  version: Version,
  files: z.array(z.string()),
  engines: z.object({ node: z.string().regex(/^>=\d+$/) }),
  napi: z.looseObject({ binaryName: z.literal(packageName), targets: z.array(z.string()) }),
})
const Python = z.object({
  project: z.object({
    name: z.literal(packageName),
    'requires-python': z.string().regex(/^>=\d+\.\d+$/),
    dynamic: z
      .array(z.string())
      .refine((fields) => fields.includes('version'), 'Python must inherit the Cargo version'),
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
  for (const name of crates)
    assert.equal(pin(cargo, name).version, '=' + version, 'Unexpected workspace pin for ' + name)

  const node = Node.parse(JSON.parse(read(nodeManifest)))
  assert.equal(cargo.workspace.package.repository, node.repository.replace('github:', 'https://github.com/'))
  assert(node.files.includes(wasmFile), `Missing ${wasmFile} in npm files`)
  assert.equal(node.version, version, 'npm and Cargo versions must match')
  assert.deepEqual(node.napi.targets.toSorted(), platforms.map((p) => p.triple).sort(), 'Unexpected native targets')
  const python = Python.parse(parse(read('bindings/python/pyproject.toml')))
  const binding = read(loader)
  for (const { target } of platforms) {
    assert(binding.includes(`require('${nativeName(target)}')`), `Missing package for ${target} in ${loader}`)
    assert(binding.includes(`require('./${nativeBinary(target)}')`), `Missing binary for ${target} in ${loader}`)
  }
  const versions = [...binding.matchAll(/bindingPackageVersion !== '([^']+)'/g)]
  assert(
    versions.length && versions.every((match) => match[1] === version),
    'Regenerate the native loader before releasing',
  )
  return { version, source, cargo, node, python, binding }
}
