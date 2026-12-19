import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { resolve } from 'node:path'
import { names, nativeNames, stable } from './catalog.mts'

export function verify(file: string, name: string, version: string) {
  const tar = (...args: string[]) => execFileSync('tar', args, { encoding: 'utf8' })
  const pkg = JSON.parse(tar('-xOf', file, 'package/package.json'))
  const files = tar('-tf', file).split(/\r?\n/)
  assert.equal(pkg.name, name)
  assert.equal(pkg.version, version)
  if (name === 'litetok') {
    assert.deepEqual(pkg.optionalDependencies, Object.fromEntries(nativeNames.map(n => [n, version])))
    const addon = pkg.exports['./node'].default
    assert.match(addon, /^\.\/[\w-]+\.js$/)
    for (const entry of ['litetok.wasm', 'wasm-bytes.js', 'native.js', addon.slice(2), 'wasm.js', 'index.d.ts']) {
      assert(files.includes('package/' + entry), entry)
    }
    assert(!files.some(f => f.endsWith('.node')))
  } else {
    assert.equal(pkg.main, 'litetok.' + name.slice('litetok-'.length) + '.node')
    assert(files.includes('package/' + pkg.main))
  }
}

export function verifiedTarballs(directory: string, version: string) {
  stable(version)
  const packages = names.map(name => ({ name, file: resolve(directory, name + '-' + version + '.tgz') }))
  for (const { name, file } of packages) verify(file, name, version)
  return packages
}
