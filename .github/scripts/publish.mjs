import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { verifiedTarballs } from './packages.mjs'

assert.equal(process.env.GITHUB_EVENT_NAME, 'push')
const [, , directory, version] = process.argv
assert.equal(process.env.GITHUB_REF, `refs/tags/v${version}`)
const registry = 'https://registry.npmjs.org/'
for (const { name, file } of verifiedTarballs(directory, version)) {
  const response = await fetch(registry + name + '/' + version)
  if (response.ok) {
    const { dist } = await response.json()
    const integrity = 'sha512-' + createHash('sha512').update(readFileSync(file)).digest('base64')
    assert.equal(dist.integrity, integrity, name + ' already exists with different contents')
    console.log('Already published:', name, version)
    continue
  }
  assert.equal(response.status, 404, 'Could not verify ' + name)
  execFileSync('npm', ['publish', file, '--ignore-scripts', '--access=public', '--registry=' + registry], {
    stdio: 'inherit',
  })
}
