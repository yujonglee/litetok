import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'

export const platforms = ['darwin-arm64', 'darwin-x64', 'linux-arm64-gnu', 'linux-x64-gnu', 'win32-x64-msvc']
export const names = [...platforms.map(target => 'litetok-' + target), 'litetok']

export function verify(file, name, version) {
  const tar = (...args) => execFileSync('tar', args, { encoding: 'utf8' })
  const pkg = JSON.parse(tar('-xOf', file, 'package/package.json'))
  const files = tar('-tf', file).split(/\r?\n/)
  assert.equal(pkg.name, name)
  assert.equal(pkg.version, version)
  if (name === 'litetok') {
    assert.deepEqual(pkg.optionalDependencies, Object.fromEntries(names.slice(0, -1).map(n => [n, version])))
    for (const entry of ['litetok.wasm', 'wasm-bytes.js', 'native.js', 'node.js', 'wasm.js', 'index.d.ts']) {
      assert(files.includes('package/' + entry), entry)
    }
    assert(!files.some(f => f.endsWith('.node')))
  } else {
    assert.equal(pkg.main, 'litetok.' + name.slice('litetok-'.length) + '.node')
    assert(files.includes('package/' + pkg.main))
  }
}

export function verifiedTarballs(directory, version) {
  const packages = names.map(name => ({ name, file: resolve(directory, name + '-' + version + '.tgz') }))
  for (const { name, file } of packages) verify(file, name, version)
  return packages
}
