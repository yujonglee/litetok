import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { mainBuilder, nativeNames, platforms, stable } from './catalog.mts'
import { verify } from './packages.mts'

const { TARGET: target, VERSION: version } = process.env
stable(version)
assert(platforms.some(p => p.target === target), 'Expected a release target')

const pack = (dir: string, name: string) => {
  execFileSync('npm', ['pack', dir, '--ignore-scripts', '--pack-destination', 'artifacts'], {
    stdio: 'inherit', shell: process.platform === 'win32',
  })
  verify('artifacts/' + name + '-' + version + '.tgz', name, version)
}

if (process.argv[2] === 'native') {
  assert.deepEqual(readdirSync('npm').sort(), platforms.map(p => p.target).sort())
  const binary = 'litetok.' + target + '.node'
  copyFileSync(binary, 'npm/' + target + '/' + binary)
  mkdirSync('artifacts')
  pack('./npm/' + target, 'litetok-' + target)
} else {
  assert.equal(process.argv[2], 'main')
  assert.equal(target, mainBuilder)
  const pkg = JSON.parse(readFileSync('package.json', 'utf8'))
  pkg.optionalDependencies = Object.fromEntries(nativeNames.map(name => [name, version]))
  mkdirSync('artifacts/main')
  for (const file of [...pkg.files, 'README.md']) copyFileSync(file, 'artifacts/main/' + file)
  writeFileSync('artifacts/main/package.json', JSON.stringify(pkg, null, 2))
  pack('./artifacts/main', 'litetok')
}
