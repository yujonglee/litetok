import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { releaseVersion } from 'nx/release'
import { crates, names, packageName } from './lib/catalog.mts'
import { manifests } from './lib/manifests.mts'
import { parseNextVersion } from './release-version.mts'

const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: { write: { type: 'boolean' }, 'dry-run': { type: 'boolean' } },
})
const [rawNext] = positionals
assert(
  rawNext && positionals.length === 1 && !(values.write && values['dry-run']),
  'Expected X.Y.Z [--write | --dry-run]',
)
const { version: current } = manifests()
const next = parseNextVersion(rawNext, current)

const git = (...args: string[]) => execFileSync('git', args, { encoding: 'utf8' }).trim()
assert.equal(git('rev-parse', '--is-shallow-repository'), 'false', 'Fetch full history to preview release notes')
const start = git(
  'log',
  '--first-parent',
  '-1',
  '--format=%H',
  '-S[workspace.package]\nversion = "' + current + '"',
  '--',
  'Cargo.toml',
)
assert(start, 'Fetch the history containing the current workspace version')
const notes = git('log', '--first-parent', '--format=- %s (%h)', start + '..HEAD')
const { workspaceVersion } = await releaseVersion({ specifier: next, dryRun: !values.write })
assert.equal(workspaceVersion, next)

console.log('## ' + next + '\n\n' + (notes || 'No changes since ' + current))
console.log('\nPyPI  ' + packageName + ' ' + next)
console.log('npm   ' + names.map((name) => name + '@' + next).join(', '))
console.log('Rust  ' + crates.map((name) => name + '@' + next).join(', '))
