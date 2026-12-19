import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { test } from 'node:test'
import semver from 'semver'
import { parse } from 'smol-toml'
import { names } from '../.github/scripts/packages.mjs'

function checkout(t) {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-test-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  execFileSync('git', ['clone', '--quiet', '--local', '--no-hardlinks', '.', dir])
  const read = file => readFileSync(join(dir, file), 'utf8')
  const current = parse(read('Cargo.toml')).workspace.package.version
  const run = (cmd, ...args) => execFileSync(cmd, args, { cwd: dir, encoding: 'utf8', stdio: 'pipe' })
  const release = (...args) => run(process.execPath, resolve('tools/release.mjs'), ...args)
  return { dir, read, run, release, current, next: semver.inc(current, 'patch') }
}

test('preview lists all packages and leaves the checkout and tags unchanged', t => {
  const { run, next, release } = checkout(t)
  run('git', '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', 'commit',
    '--quiet', '--allow-empty', '--no-gpg-sign', '-m', 'fix: preserve empty inputs')
  const tags = run('git', 'tag')
  const preview = release(next)
  assert(preview.includes('## ' + next))
  assert(preview.includes('fix: preserve empty inputs'))
  assert(preview.includes('PyPI  litetok ' + next))
  for (const name of names) assert(preview.includes(name + '@' + next))
  assert.equal(release(next, '--dry-run'), preview)
  assert.equal(run('git', 'status', '--porcelain'), '')
  assert.equal(run('git', 'tag'), tags)
})

test('writing updates inherited versions, exact pins, and both lockfiles together', t => {
  const { dir, run, next, release, read } = checkout(t)
  const before = parse(read('Cargo.lock'))
  const head = run('git', 'rev-parse', 'HEAD')
  release(next, '--write')
  const { workspace } = parse(read('Cargo.toml'))
  assert.equal(workspace.package.version, next)
  for (const dep of Object.values(workspace.dependencies)) {
    if (dep.path && dep.version) assert.equal(dep.version, '=' + next)
  }
  const versions = new Map(parse(read('Cargo.lock')).package.filter(p => !p.source).map(p => [p.name, p.version]))
  for (const name of ['litetok-node', 'litetok-python', 'litetok-wasm']) assert.equal(versions.get(name), next)
  const external = lock => lock.package.filter(p => p.source)
  assert.deepEqual(external(parse(read('Cargo.lock'))), external(before))
  const npm = JSON.parse(read('bindings/node/package-lock.json'))
  assert.equal(npm.version, next)
  assert.equal(npm.packages[''].version, next)
  assert.equal(JSON.parse(read('bindings/node/package.json')).version, next)
  assert.equal(run('git', 'rev-parse', 'HEAD'), head)

  for (const name of names.slice(0, -1)) {
    const path = join(dir, 'bindings/node/node_modules', name)
    mkdirSync(path, { recursive: true })
    writeFileSync(join(path, 'package.json'), JSON.stringify({ name, version: next }))
    writeFileSync(join(path, 'index.js'), 'exports.tokenizers = () => ["ready"]')
  }
  const loaded = run(process.execPath, '-e', `
    process.env.NAPI_RS_ENFORCE_VERSION_CHECK = '1'
    import('./bindings/node/native.js').then(binding => console.log(binding.tokenizers()[0]))
  `)
  assert.equal(loaded.trim(), 'ready')
})

test('invalid release requests and uncommitted version edits cannot be written over', t => {
  const { dir, read, run, release, current, next } = checkout(t)
  for (const value of [current, next + '-rc.1', 'v' + next]) {
    assert.throws(() => release(value, '--write'), /stable version greater/)
  }
  assert.throws(() => release(next, '--dry-run', '--write'), /Expected X.Y.Z/)
  assert.equal(run('git', 'status', '--porcelain'), '')
  appendFileSync(join(dir, 'Cargo.toml'), '\n')
  const original = read('Cargo.toml')
  assert.throws(() => release(next, '--write'), /pending version file changes/)
  assert.equal(read('Cargo.toml'), original)
})

test('the release planner passes the same tool versions to hosted and container builds', t => {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-plan-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const output = join(dir, 'output')
  execFileSync('python', ['.github/scripts/plan.py'], {
    env: { ...process.env, GITHUB_EVENT_NAME: 'pull_request', GITHUB_OUTPUT: output },
  })
  const line = readFileSync(output, 'utf8').split('\n').find(row => row.startsWith('tools='))
  const { tools } = parse(readFileSync('mise.toml', 'utf8'))
  const pins = JSON.parse(line.slice('tools='.length))
  for (const name of ['node', 'npm', 'python', 'maturin']) assert.equal(pins[name], tools[name])
  assert.equal(pins.rust, tools.rust.version)
})
