import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { names, platforms, verify } from './packages.mjs'

const [, , target, version] = process.argv
assert.deepEqual(readdirSync('npm').sort(), platforms)
assert(platforms.includes(target))
const binary = 'litetok.' + target + '.node'
copyFileSync(binary, 'npm/' + target + '/' + binary)
mkdirSync('artifacts')
function pack(dir, name) {
  execFileSync('npm', ['pack', dir, '--ignore-scripts', '--pack-destination', 'artifacts'], {
    stdio: 'inherit', shell: process.platform === 'win32',
  })
  verify('artifacts/' + name + '-' + version + '.tgz', name, version)
}

pack('./npm/' + target, 'litetok-' + target)
if (target === 'linux-x64-gnu') {
  const pkg = JSON.parse(readFileSync('package.json'))
  pkg.optionalDependencies = Object.fromEntries(names.slice(0, -1).map(name => [name, version]))
  writeFileSync('package.json', JSON.stringify(pkg, null, 2))
  pack('.', 'litetok')
}
