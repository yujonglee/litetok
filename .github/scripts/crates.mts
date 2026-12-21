import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parseArgs } from 'node:util'
import { z } from 'zod'
import { metadata } from '../../tools/lib/cargo.mts'
import { checkReleaseTag, type Crate, crates, packageName, Version } from '../../tools/lib/catalog.mts'

const Entry = z.object({ name: z.string(), vers: z.string(), cksum: z.string(), yanked: z.boolean() })

// https://doc.rust-lang.org/cargo/reference/registry-index.html#index-files
export function crateIndexUrl(name: string) {
  const key = name.toLowerCase()
  let prefix = key.slice(0, 2) + '/' + key.slice(2, 4)
  if (key.length <= 2) prefix = String(key.length)
  if (key.length === 3) prefix = '3/' + key[0]
  return `https://index.crates.io/${prefix}/${key}`
}

export async function unpublished(version: Version, archive: (name: Crate) => Buffer, request = fetch) {
  const pending: Crate[] = []
  for (const name of crates) {
    const response = await request(crateIndexUrl(name), { signal: AbortSignal.timeout(30000) })
    if (response.status === 404) {
      pending.push(name)
      continue
    }
    assert(response.ok, `Cannot check ${name} on crates.io (HTTP ${response.status})`)
    const entries = (await response.text())
      .trim()
      .split('\n')
      .map((line) => Entry.parse(JSON.parse(line)))
    const entry = entries.find((row) => row.vers === version)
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
  const { positionals, values } = parseArgs({
    allowPositionals: false,
    options: { 'dry-run': { type: 'boolean' }, publish: { type: 'boolean' } },
  })
  assert(
    positionals.length === 0 && Boolean(values['dry-run']) !== Boolean(values.publish),
    'Expected --dry-run or --publish',
  )
  const mode = values['dry-run'] ? '--dry-run' : '--publish'
  const { packages, target_directory } = metadata()
  const version = Version.parse(packages.find((pkg) => pkg.name === packageName)?.version)
  const publishable = packages.filter((pkg) => pkg.publish === null || pkg.publish.includes('crates-io'))
  assert.deepEqual(new Set(publishable.map((pkg) => pkg.name)), new Set(crates), 'Review the public crate list')
  for (const name of crates) {
    assert.equal(publishable.find((pkg) => pkg.name === name)?.version, version, `Expected ${name}@${version}`)
  }
  const cargo = (command: 'package' | 'publish', names: readonly Crate[], ...options: string[]) =>
    execFileSync(
      'cargo',
      [command, '--locked', '--registry', 'crates-io', ...names.flatMap((name) => ['-p', name]), ...options],
      { stdio: 'inherit' },
    )
  if (mode === '--dry-run') {
    cargo('publish', crates, '--dry-run')
  } else {
    assert(!process.env.NX_DRY_RUN, 'Cannot upload in a dry run')
    if (process.env.CI || process.env.GITHUB_ACTIONS) checkReleaseTag(version, process.env)
    cargo('package', crates, '--no-verify')
    const pending = await unpublished(version, (name) =>
      readFileSync(join(target_directory, 'package', `${name}-${version}.crate`)),
    )
    const options = process.env.GITHUB_ACTIONS ? ['--no-verify'] : []
    if (pending.length) cargo('publish', pending, ...options)
  }
}
