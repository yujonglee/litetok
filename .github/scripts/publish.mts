import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { checkReleaseTag } from './catalog.mts'
import { verifiedTarballs } from './packages.mts'

const registry = 'https://registry.npmjs.org/'

export async function pendingTarballs(directory: string, version: string, request = fetch) {
  const pending: string[] = []
  for (const { name, file } of verifiedTarballs(directory, version)) {
    const response = await request(registry + name + '/' + version, { signal: AbortSignal.timeout(30000) })
    if (response.status === 404) {
      pending.push(file)
      continue
    }
    assert(response.ok, 'Could not verify ' + name)
    const pkg = await response.json()
    const integrity = 'sha512-' + createHash('sha512').update(readFileSync(file)).digest('base64')
    assert.equal(pkg.dist.integrity, integrity, name + ' already exists with different contents')
  }
  return pending
}

if (import.meta.main) {
  const [, , directory, version] = process.argv
  assert(directory && version && process.argv.length === 4)
  assert(!process.env.NX_DRY_RUN, 'Cannot upload in a dry run')
  checkReleaseTag(version, process.env)
  for (const file of await pendingTarballs(directory, version)) {
    execFileSync('npm', ['publish', file, '--ignore-scripts', '--access=public', '--registry=' + registry], {
      stdio: 'inherit',
    })
  }
}
