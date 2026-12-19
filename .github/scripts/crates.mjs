import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

export const crates = [
  'litetok-registry', 'litetok-core', 'litetok-runtime', 'litetok-napi', 'litetok-pyo3', 'litetok',
]

export function checkReleaseTag(version, env) {
  assert.equal(env.GITHUB_EVENT_NAME, 'push', 'Rust publishing requires a tag push')
  assert.equal(env.GITHUB_REF, 'refs/tags/v' + version, 'Tag must match the crate version')
}

export async function unpublished(version, archive, request = fetch) {
  const pending = []
  for (const name of crates) {
    const response = await request('https://index.crates.io/li/te/' + name, { signal: AbortSignal.timeout(30000) })
    if (response.status === 404) {
      pending.push(name)
      continue
    }
    assert(response.ok, `Cannot check ${name} on crates.io (HTTP ${response.status})`)
    const entries = (await response.text()).trim().split('\n').map(line => JSON.parse(line))
    const entry = entries.find(row => row.vers === version)
    if (!entry) {
      pending.push(name)
      continue
    }
    assert.equal(entry.name, name)
    assert.equal(entry.yanked, false, `${name}@${version} was yanked`)
    const checksum = createHash('sha256').update(archive(name)).digest('hex')
    assert.equal(entry.cksum, checksum, `${name}@${version} already exists with different contents`)
    console.log('Already published:', name, version)
  }
  return pending
}

if (import.meta.main) {
  const [, , mode] = process.argv
  assert(process.argv.length === 3 && ['--dry-run', '--publish'].includes(mode))
  const { packages, target_directory } = JSON.parse(execFileSync('cargo', [
    'metadata', '--locked', '--no-deps', '--format-version', '1',
  ]))
  const version = packages.find(pkg => pkg.name === 'litetok').version
  for (const name of crates) {
    const pkg = packages.find(pkg => pkg.name === name)
    assert(pkg && pkg.version === version && (pkg.publish === null || pkg.publish.includes('crates-io')),
      `Expected publishable ${name}@${version}`)
  }
  const cargo = (command, names, ...options) => execFileSync('cargo', [
    command, '--locked', '--registry', 'crates-io', ...names.flatMap(name => ['-p', name]), ...options,
  ], { stdio: 'inherit' })
  if (mode === '--dry-run') {
    cargo('publish', crates, '--dry-run')
  } else {
    if (process.env.GITHUB_ACTIONS) checkReleaseTag(version, process.env)
    cargo('package', crates, '--no-verify')
    const pending = await unpublished(version, name =>
      readFileSync(join(target_directory, 'package', `${name}-${version}.crate`)))
    const options = process.env.GITHUB_ACTIONS ? ['--no-verify'] : []
    if (pending.length) cargo('publish', pending, ...options)
  }
}
