import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
  appendFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { test } from 'node:test'
import semver from 'semver'
import { parse } from 'smol-toml'
import { checkReleaseTag, crates, mainBuilder, names, platforms } from '../.github/scripts/catalog.mts'
import { unpublished } from '../.github/scripts/crates.mts'
import { plan } from '../.github/scripts/plan.mts'
import { pendingTarballs } from '../.github/scripts/publish.mts'

function checkout(t) {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-test-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  execFileSync('git', ['clone', '--quiet', '--local', '--no-hardlinks', '.', dir])
  symlinkSync(resolve('node_modules'), join(dir, 'node_modules'), 'junction')
  appendFileSync(join(dir, '.git/info/exclude'), '\n/node_modules\n')
  const read = (file) => readFileSync(join(dir, file), 'utf8')
  const current = parse(read('Cargo.toml')).workspace.package.version
  const run = (cmd, ...args) => execFileSync(cmd, args, { cwd: dir, encoding: 'utf8', stdio: 'pipe' })
  const release = (...args) => run(process.execPath, 'tools/release.mts', ...args)
  return { dir, read, run, release, current, next: semver.inc(current, 'patch') }
}

test('preview lists all packages and leaves the checkout and tags unchanged', (t) => {
  const { run, next, release } = checkout(t)
  run(
    'git',
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.invalid',
    'commit',
    '--quiet',
    '--allow-empty',
    '--no-gpg-sign',
    '-m',
    'fix: preserve empty inputs',
  )
  const tags = run('git', 'tag')
  const preview = release(next)
  assert(preview.includes('## ' + next))
  assert(preview.includes('fix: preserve empty inputs'))
  assert(preview.includes('PyPI  litetok ' + next))
  for (const name of names) assert(preview.includes(name + '@' + next))
  const { packages } = JSON.parse(run('cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1'))
  const rust = packages.filter((pkg) => pkg.publish === null || pkg.publish.includes('crates-io'))
  assert.deepEqual(new Set(crates), new Set(rust.map((pkg) => pkg.name)))
  for (const pkg of rust) assert(preview.includes(pkg.name + '@' + next))
  assert.equal(release(next, '--dry-run'), preview)
  assert.equal(run('git', 'status', '--porcelain'), '')
  assert.equal(run('git', 'tag'), tags)
})

test('only a matching tag push can publish Rust and npm in Actions', () => {
  const tag = { GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/tags/v1.2.3' }
  checkReleaseTag('1.2.3', tag)
  assert.throws(() => checkReleaseTag('1.2.4', tag), /Tag must match/)
  assert.throws(() => checkReleaseTag('1.2.3', { ...tag, GITHUB_REF: 'refs/heads/main' }), /Tag must match/)
  for (const event of ['pull_request', 'workflow_dispatch']) {
    assert.throws(() => checkReleaseTag('1.2.3', { ...tag, GITHUB_EVENT_NAME: event }), /tag push/)
  }
})

test('main pushes build just the size artifacts and tag pushes still require ancestry', () => {
  const push = { GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/heads/main', SIZE_ONLY: 'true' }
  const { version, matrix, sizePlatform } = plan(push, () => assert.fail('Unexpected ancestry check'))
  const { target } = parse(readFileSync('tools/size/size.toml', 'utf8'))
  assert.equal(sizePlatform.target, target)
  assert.deepEqual(new Set(matrix.include.map((job) => job.target)), new Set([mainBuilder, target]))
  assert.equal(matrix.include.find((job) => job.target === mainBuilder).task, 'pack')
  const tag = { ...push, GITHUB_REF: 'refs/tags/v' + version }
  assert.throws(
    () =>
      plan(tag, () => {
        throw new Error('unmerged')
      }),
    /unmerged/,
  )
})

test('the release planner only accepts merged tags and explicit PyPI requests on main', () => {
  const pr = { GITHUB_EVENT_NAME: 'pull_request' }
  const fail = () => assert.fail('Unexpected ancestry check')
  const { version, matrix } = plan(pr, fail)
  assert.deepEqual(
    matrix.include.map((job) => job.target),
    platforms.map((p) => p.target),
  )
  assert.equal(matrix.include.filter((job) => job.task === 'pack').length, 1)
  const tag = { GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/tags/v' + version }
  assert.throws(
    () =>
      plan(tag, () => {
        throw new Error('unmerged')
      }),
    /unmerged/,
  )
  assert.equal(plan(tag, () => {}).version, version)
  assert.throws(() => plan({ ...tag, GITHUB_REF: 'refs/heads/main' }, fail), /Tag must match/)
  const manual = { GITHUB_EVENT_NAME: 'workflow_dispatch', GITHUB_REF: 'refs/heads/main', CONFIRM: version }
  assert.equal(plan(manual, fail).version, version)
  assert.throws(() => plan({ ...manual, CONFIRM: semver.inc(version, 'patch') }, fail), /Confirm/)
  assert.throws(() => plan({ ...manual, GITHUB_REF: tag.GITHUB_REF }, fail), /Confirm/)
  assert.throws(() => plan({ GITHUB_EVENT_NAME: 'pull_request_target' }, fail), /Unexpected/)
})

test('publish scripts only import each other, Node, and the production dependencies', () => {
  const { dependencies } = JSON.parse(readFileSync('package.json', 'utf8'))
  for (const file of readdirSync('.github/scripts').filter((name) => name.endsWith('.mts'))) {
    for (const [, specifier] of readFileSync(join('.github/scripts', file), 'utf8').matchAll(/ from '([^']+)'/g)) {
      assert(/^(\.\/|node:)/.test(specifier) || specifier in dependencies, file + ' imports ' + specifier)
    }
  }
})

test('npm retries verify the whole batch and keep the main tarball last', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-npm-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const version = '1.2.3'
  const archive = (name) => join(dir, name + '-' + version + '.tgz')
  const native = names.slice(0, -1)
  for (const name of names) {
    const cwd = join(dir, name)
    const root = join(cwd, 'package')
    mkdirSync(root, { recursive: true })
    const main = name.replace('litetok-', 'litetok.') + '.node'
    const fields =
      name === 'litetok'
        ? {
            exports: { './node': { default: './addon.js' } },
            optionalDependencies: Object.fromEntries(native.map((n) => [n, version])),
          }
        : { main }
    const files =
      name === 'litetok' ? ['litetok.wasm', 'wasm-bytes.js', 'native.js', 'addon.js', 'wasm.js', 'index.d.ts'] : [main]
    for (const file of files) writeFileSync(join(root, file), name)
    writeFileSync(join(root, 'package.json'), JSON.stringify({ name, version, ...fields }))
    execFileSync('tar', ['-czf', archive(name), 'package'], { cwd })
  }
  const missing = () => new Response(null, { status: 404 })
  const complete = (url) => {
    const file = archive(new URL(url).pathname.split('/')[1])
    const integrity = 'sha512-' + createHash('sha512').update(readFileSync(file)).digest('base64')
    return Response.json({ dist: { integrity } })
  }
  const fresh = await pendingTarballs(dir, version, missing)
  assert.deepEqual(fresh, names.map(archive))
  assert.equal(fresh.at(-1), archive('litetok'))
  assert.deepEqual(await pendingTarballs(dir, version, complete), [])
  const partial = (url) => (url.includes(native[0]) ? complete(url) : missing())
  assert.deepEqual(await pendingTarballs(dir, version, partial), fresh.slice(1))
  const conflict = (url) =>
    url.includes('/litetok/') ? Response.json({ dist: { integrity: 'different' } }) : missing()
  await assert.rejects(pendingTarballs(dir, version, conflict), /different contents/)
  await assert.rejects(
    pendingTarballs(dir, version, () => new Response(null, { status: 503 })),
    /Could not verify/,
  )
})

test('Rust retries skip matching archives and keep new crates and versions in the release', async () => {
  const version = '1.2.3'
  const archive = (name) => Buffer.from(name)
  const index = async (url) => {
    const name = new URL(url).pathname.split('/').at(-1)
    if (name === 'litetok') return new Response(null, { status: 404 })
    const cksum = createHash('sha256').update(archive(name)).digest('hex')
    const versions = name === 'litetok-runtime' ? ['1.2.2'] : ['1.2.2', version]
    return new Response(versions.map((vers) => JSON.stringify({ name, vers, cksum, yanked: false })).join('\n'))
  }
  assert.deepEqual(await unpublished(version, archive, index), ['litetok-runtime', 'litetok'])
  assert.deepEqual(await unpublished('1.2.4', archive, index), crates)
  assert.deepEqual(await unpublished('1.2.2', archive, index), ['litetok'])
  const complete = async (url) => {
    const name = new URL(url).pathname.split('/').at(-1)
    const cksum = createHash('sha256').update(archive(name)).digest('hex')
    return Response.json({ name, vers: version, cksum, yanked: false })
  }
  assert.deepEqual(await unpublished(version, archive, complete), [])
  await assert.rejects(
    unpublished(version, () => Buffer.from('changed'), index),
    /different contents/,
  )
})

test('Rust retries stop on a yanked version or a failed registry check', async () => {
  const version = '1.2.3'
  const yanked = async () => Response.json({ name: crates[0], vers: version, cksum: '', yanked: true })
  await assert.rejects(unpublished(version, null, yanked), /was yanked/)
  const unavailable = async () => new Response(null, { status: 503 })
  await assert.rejects(unpublished(version, null, unavailable), /HTTP 503/)
})

test('writing updates Cargo and Node versions without changing pnpm dependencies', (t) => {
  const { dir, run, next, release, read } = checkout(t)
  const before = parse(read('Cargo.lock'))
  const pnpmLock = read('pnpm-lock.yaml')
  const head = run('git', 'rev-parse', 'HEAD')
  release(next, '--write')
  const { workspace } = parse(read('Cargo.toml'))
  assert.equal(workspace.package.version, next)
  for (const dep of Object.values(workspace.dependencies)) {
    if (dep.path && dep.version) assert.equal(dep.version, '=' + next)
  }
  const versions = new Map(
    parse(read('Cargo.lock'))
      .package.filter((p) => !p.source)
      .map((p) => [p.name, p.version]),
  )
  for (const name of ['litetok-node', 'litetok-python', 'litetok-wasm']) assert.equal(versions.get(name), next)
  const external = (lock) => lock.package.filter((p) => p.source)
  assert.deepEqual(external(parse(read('Cargo.lock'))), external(before))
  assert.equal(read('pnpm-lock.yaml'), pnpmLock)
  assert.equal(JSON.parse(read('bindings/node/package.json')).version, next)
  assert.equal(run('git', 'rev-parse', 'HEAD'), head)
  assert.equal(run('git', 'diff', '--cached', '--name-only'), '')

  for (const name of names.slice(0, -1)) {
    const path = join(dir, 'bindings/node/node_modules', name)
    mkdirSync(path, { recursive: true })
    writeFileSync(join(path, 'package.json'), JSON.stringify({ name, version: next }))
    writeFileSync(join(path, 'index.js'), 'exports.tokenizers = () => ["ready"]')
  }
  const loaded = run(
    process.execPath,
    '-e',
    `
    process.env.NAPI_RS_ENFORCE_VERSION_CHECK = '1'
    import('./bindings/node/native.js').then(binding => console.log(binding.tokenizers()[0]))
  `,
  )
  assert.equal(loaded.trim(), 'ready')
})

test('invalid release requests and uncommitted version edits cannot be written over', (t) => {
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

test('the release planner passes the same tool versions to hosted and container builds', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-plan-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const output = join(dir, 'output')
  execFileSync(process.execPath, ['.github/scripts/plan.mts'], {
    env: { ...process.env, GITHUB_EVENT_NAME: 'pull_request', GITHUB_OUTPUT: output },
  })
  const line = readFileSync(output, 'utf8')
    .split('\n')
    .find((row) => row.startsWith('tools='))
  const { tools } = parse(readFileSync('mise.toml', 'utf8'))
  const pins = JSON.parse(line.slice('tools='.length))
  for (const name of ['node', 'npm', 'python', 'maturin']) assert.equal(pins[name], tools[name])
  assert.equal(pins.rust, tools.rust.version)
})
