import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, sep } from 'node:path'
import { parseArgs } from 'node:util'
import semver from 'semver'
import { parse } from 'smol-toml'
import { names } from '../.github/scripts/packages.mjs'
import { crates } from '../.github/scripts/crates.mjs'

const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: { write: { type: 'boolean' }, 'dry-run': { type: 'boolean' } },
})
const [next] = positionals
assert(positionals.length === 1 && !(values.write && values['dry-run']), 'Expected X.Y.Z [--write | --dry-run]')

const loader = 'bindings/node/native.js'
const files = ['Cargo.toml', 'Cargo.lock', 'bindings/node/package.json', 'bindings/node/package-lock.json', loader]
const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()
assert(!git('status', '--porcelain', '--', ...files), 'Commit or stash pending version file changes first')

const source = readFileSync('Cargo.toml', 'utf8')
const expected = parse(source)
const current = expected.workspace.package.version
assert(semver.valid(next) === next && !semver.prerelease(next) && semver.gt(next, current),
  'Expected a stable version greater than ' + current)
const node = JSON.parse(readFileSync('bindings/node/package.json'))
assert(node.name === 'litetok' && node.version === current, 'npm and Cargo must start at the same version')

expected.workspace.package.version = next
for (const dep of Object.values(expected.workspace.dependencies)) {
  if (!dep.path || !dep.version) continue
  assert.equal(dep.version, '=' + current, 'Unexpected workspace pin for ' + dep.path)
  dep.version = '=' + next
}
const updated = source.replace('version = "' + current + '"', 'version = "' + next + '"')
  .replaceAll('version = "=' + current + '"', 'version = "=' + next + '"')
assert.deepEqual(parse(updated), expected, 'Only the workspace version and local dependency pins may change')

assert.equal(git('rev-parse', '--is-shallow-repository'), 'false', 'Fetch full history to preview release notes')
const start = git('log', '--first-parent', '-1', '--format=%H', '-Sversion = "' + current + '"', '--', 'Cargo.toml')
assert(start, 'Fetch the history containing the current workspace version')
const notes = git('log', '--first-parent', '--format=- %s (%h)', start + '..HEAD')
const dir = mkdtempSync(join(tmpdir(), 'litetok-release-'))
try {
  git('checkout-index', '--all', '--prefix=' + dir + sep)
  writeFileSync(join(dir, 'Cargo.toml'), updated)
  const binding = readFileSync(loader, 'utf8')
  const versions = [...binding.matchAll(/bindingPackageVersion !== '([^']+)'/g)]
  assert(versions.length && versions.every(match => match[1] === current), 'Regenerate the native loader before releasing')
  const updatedBinding = binding
    .replaceAll(`bindingPackageVersion !== '${current}'`, `bindingPackageVersion !== '${next}'`)
    .replaceAll(`expected ${current} but got`, `expected ${next} but got`)
  writeFileSync(join(dir, loader), updatedBinding)
  execFileSync('cargo', ['update', '--workspace', '--quiet'], { cwd: dir })
  execFileSync('npm', ['version', next, '--ignore-scripts', '--no-git-tag-version'], {
    cwd: join(dir, 'bindings/node'),
  })
  const nextNode = JSON.parse(readFileSync(join(dir, 'bindings/node/package.json')))
  assert.deepEqual(nextNode, { ...node, version: next })
  const lock = JSON.parse(readFileSync(join(dir, 'bindings/node/package-lock.json')))
  assert.equal(lock.version, next)
  assert.equal(lock.packages[''].version, next)

  console.log('## ' + next + '\n\n' + (notes || 'No changes since ' + current))
  console.log('\nPyPI  litetok ' + next)
  console.log('npm   ' + names.map(name => name + '@' + next).join(', '))
  console.log('Rust  ' + crates.map(name => name + '@' + next).join(', '))
  console.log('\n' + (values.write ? 'Updating' : 'Would update'), files.join(', '))
  if (values.write) {
    assert(!git('status', '--porcelain', '--', ...files), 'Version files changed while preparing the release')
    for (const file of files) copyFileSync(join(dir, file), file)
  }
} finally {
  rmSync(dir, { recursive: true, force: true })
}
