import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { z } from 'zod'
import {
  mainBuilder,
  nativeBinary,
  nativeName,
  nativeNames,
  packageName,
  type PackageName,
  Platform,
  platforms,
  Version,
} from '../../tools/lib/catalog.mts'
import { verify } from '../../tools/lib/packages.mts'

const { TARGET: target, VERSION: version } = z.object({ TARGET: Platform, VERSION: Version }).parse(process.env)

const pack = (dir: string, name: PackageName) => {
  copyFileSync('../../LICENSE', dir + '/LICENSE')
  execFileSync('npm', ['pack', dir, '--ignore-scripts', '--pack-destination', 'artifacts'], {
    stdio: 'inherit',
    shell: process.platform === 'win32',
  })
  verify('artifacts/' + name + '-' + version + '.tgz', name, version)
}

const { positionals } = parseArgs({ allowPositionals: true })
const [mode] = z.tuple([z.enum(['native', 'main'])]).parse(positionals)

if (mode === 'native') {
  assert.deepEqual(readdirSync('npm').sort(), platforms.map((p) => p.target).sort())
  const binary = nativeBinary(target)
  copyFileSync(binary, 'npm/' + target + '/' + binary)
  mkdirSync('artifacts')
  pack('./npm/' + target, nativeName(target))
} else {
  assert.equal(target, mainBuilder)
  const pkg = z.looseObject({ files: z.array(z.string()) }).parse(JSON.parse(readFileSync('package.json', 'utf8')))
  pkg.optionalDependencies = Object.fromEntries(nativeNames.map((name) => [name, version]))
  mkdirSync('artifacts/main')
  for (const file of [...pkg.files, 'README.md']) copyFileSync(file, 'artifacts/main/' + file)
  writeFileSync('artifacts/main/package.json', JSON.stringify(pkg, null, 2))
  pack('./artifacts/main', packageName)
}
