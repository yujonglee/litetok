import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
  appendFileSync,
  lstatSync,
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
import { test, type TestContext } from 'node:test'
import semver from 'semver'
import { parse } from 'smol-toml'
import { runtimeModules } from './lib/packages.mts'
import {
  checkReleaseTag,
  crates,
  mainBuilder,
  names,
  nativeNames,
  npmRegistry,
  packageName,
  platforms,
  Version,
  type Crate,
} from './lib/catalog.mts'
import { manifests, nodeManifest } from './lib/manifests.mts'
import { bootstrapTarballs } from '../.github/scripts/bootstrap-npm.mts'
import { crateIndexUrl, unpublished } from '../.github/scripts/crates.mts'
import { plan } from '../.github/scripts/plan.mts'
import { preflight } from '../.github/scripts/preflight.mts'
import { pendingTarballs } from '../.github/scripts/publish.mts'

function checkout(t: TestContext) {
  const dir = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-test-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  execFileSync('git', ['clone', '--quiet', '--local', '--no-hardlinks', '.', dir])
  symlinkSync(resolve('node_modules'), join(dir, 'node_modules'), 'junction')
  appendFileSync(join(dir, '.git/info/exclude'), '\n/node_modules\n')
  const read = (file: string) => readFileSync(join(dir, file), 'utf8')
  const parsedCargo = parse(read('Cargo.toml')) as { workspace: { package: { version: string } } }
  const current = parsedCargo.workspace.package.version
  const next = semver.inc(current, 'patch')
  assert(next)
  // An Nx daemon would outlive the command and write to `.nx` while the checkout is being removed.
  const env = { ...process.env, NX_DAEMON: 'false' }
  const run = (cmd: string, ...args: string[]) =>
    execFileSync(cmd, args, { cwd: dir, encoding: 'utf8', stdio: 'pipe', env })
  const release = (...args: string[]) => run(process.execPath, 'tools/release.mts', ...args)
  return { dir, read, run, release, current, next }
}

test('preview lists all packages and leaves the checkout and tags unchanged', (t) => {
  const { dir, run, current, next, release } = checkout(t)
  appendFileSync(join(dir, 'Cargo.toml'), `\n[workspace.dependencies.example]\nversion = "${current}"\n`)
  run(
    'git',
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.invalid',
    'commit',
    '--quiet',
    '--no-gpg-sign',
    '-m',
    'chore: add a dependency matching the workspace version',
    '--',
    'Cargo.toml',
  )
  const tags = run('git', 'tag')
  const preview = release(next)
  assert(preview.includes('## ' + next))
  assert(preview.includes('chore: add a dependency matching the workspace version'))
  assert(preview.includes('PyPI  ' + packageName + ' ' + next))
  for (const name of names) assert(preview.includes(name + '@' + next))
  const { packages } = JSON.parse(run('cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1')) as {
    packages: Array<{ name: string; publish: string[] | null }>
  }
  const rust = packages.filter((pkg) => pkg.publish === null || pkg.publish.includes('crates-io'))
  assert.deepEqual(new Set(crates), new Set(rust.map((pkg) => pkg.name)))
  for (const pkg of rust) assert(preview.includes(pkg.name + '@' + next))
  assert.equal(release(next, '--dry-run'), preview)
  assert.equal(run('git', 'status', '--porcelain'), '')
  assert.equal(run('git', 'tag'), tags)
})

test('release planning rejects a stale native loader even when its version matches', (t) => {
  const { dir, read } = checkout(t)
  const loader = 'bindings/node/native.js'
  writeFileSync(join(dir, loader), read(loader).replaceAll(packageName + '-' + mainBuilder, 'previous-name'))
  assert.throws(() => manifests(dir), /Missing package/)
})

test('only a matching tag push can publish Rust and npm in Actions', () => {
  const tag = { GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/tags/v1.2.3' }
  checkReleaseTag(Version.parse('1.2.3'), tag)
  assert.throws(() => checkReleaseTag(Version.parse('1.2.4'), tag), /Tag must match/)
  assert.throws(
    () => checkReleaseTag(Version.parse('1.2.3'), { ...tag, GITHUB_REF: 'refs/heads/main' }),
    /Tag must match/,
  )
  for (const event of ['pull_request', 'workflow_dispatch']) {
    assert.throws(() => checkReleaseTag(Version.parse('1.2.3'), { ...tag, GITHUB_EVENT_NAME: event }), /tag push/)
  }
})

test('main pushes build just the size artifacts and tag pushes still require ancestry', () => {
  const push = { GITHUB_EVENT_NAME: 'push', GITHUB_REF: 'refs/heads/main', SIZE_ONLY: 'true' }
  const { version, matrix, sizePlatform } = plan(push, () => assert.fail('Unexpected ancestry check'))
  const { target } = parse(readFileSync('tools/size/size.toml', 'utf8')) as { target: string }
  assert.equal(sizePlatform.target, target)
  assert.deepEqual(new Set(matrix.include.map((job) => job.target)), new Set([mainBuilder, target]))
  assert.equal(matrix.include.find((job) => job.target === mainBuilder)?.task, 'pack')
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
    matrix.include.map((job) => job.native),
    nativeNames,
  )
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
  const bumped = semver.inc(version, 'patch')
  assert(bumped)
  assert.throws(() => plan({ ...manual, CONFIRM: bumped }, fail), /Confirm/)
  assert.throws(() => plan({ ...manual, GITHUB_REF: tag.GITHUB_REF }, fail), /Confirm/)
  assert.throws(() => plan({ GITHUB_EVENT_NAME: 'pull_request_target' }, fail), /Unexpected/)
})

test('publish scripts and tools/lib only import one-way, Node, and production dependencies', () => {
  const { dependencies } = JSON.parse(readFileSync('package.json', 'utf8')) as {
    dependencies: Record<string, string>
  }
  for (const file of readdirSync('.github/scripts').filter((name) => name.endsWith('.mts'))) {
    for (const [, specifier] of readFileSync(join('.github/scripts', file), 'utf8').matchAll(/ from '([^']+)'/g)) {
      assert(
        specifier && (/^(\.\/|\.\.\/\.\.\/tools\/lib\/|node:)/.test(specifier) || specifier in dependencies),
        `.github/scripts/${file} imports ${specifier}`,
      )
    }
  }
  for (const file of readdirSync('tools/lib').filter((name) => name.endsWith('.mts'))) {
    for (const [, specifier] of readFileSync(join('tools/lib', file), 'utf8').matchAll(/ from '([^']+)'/g)) {
      assert(
        specifier && (/^(\.\/|node:)/.test(specifier) || specifier in dependencies),
        `tools/lib/${file} imports ${specifier}`,
      )
    }
  }
  for (const file of readdirSync('tools').filter((name) => name.endsWith('.mts') && !name.endsWith('.test.mts'))) {
    for (const [, specifier] of readFileSync(join('tools', file), 'utf8').matchAll(/ from '([^']+)'/g)) {
      assert(
        specifier && !specifier.includes('.github/scripts'),
        `tools/${file} must not import from .github/scripts: ${specifier}`,
      )
    }
  }
})

test('the wheel and providers crate keep the MIT license when Git symlinks are disabled', () => {
  for (const file of ['bindings/python/LICENSE', 'crates/stopdividingbyfour-providers/LICENSE']) {
    assert(lstatSync(file).isFile())
    assert.equal(readFileSync(file, 'utf8'), readFileSync('LICENSE', 'utf8'))
  }
})

const publishedNpm = () => Response.json({ versions: { '0.0.0-stage': {}, '1.0.0': {} } })
const stagedNpm = () => Response.json({ versions: { '0.0.0-stage': {} } })

test('tag preflight checks every registry name and reports all missing packages', async () => {
  const urls = [...crates.map(crateIndexUrl), ...names.map((name) => npmRegistry + name)]
  const checked: string[] = []
  await preflight(async (url) => {
    checked.push(String(url))
    return String(url).startsWith(npmRegistry) ? publishedNpm() : new Response()
  })
  assert.deepEqual(checked, urls)
  const missing = [crateIndexUrl(crates[0]), npmRegistry + packageName]
  await assert.rejects(
    preflight(async (url) => (missing.includes(String(url)) ? new Response(null, { status: 404 }) : publishedNpm())),
    (error: Error) => missing.every((url) => error.message.includes(url)),
  )
  await assert.rejects(
    preflight(async (url) => (url === npmRegistry + packageName ? stagedNpm() : publishedNpm())),
    /Bootstrap these names before tagging/,
  )
  await assert.rejects(
    preflight(async () => new Response(null, { status: 503 })),
    /HTTP 503/,
  )
})

test('npm retries verify the whole batch and keep the main tarball last', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-npm-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const version = Version.parse('1.2.3')
  const archive = (name: string) => join(dir, name + '-' + version + '.tgz')
  const manifest = JSON.parse(readFileSync(nodeManifest, 'utf8')) as { exports: object; files: string[] }
  const pack = (name: string) => execFileSync('tar', ['-czf', archive(name), 'package'], { cwd: join(dir, name) })
  for (const name of names) {
    const cwd = join(dir, name)
    const root = join(cwd, 'package')
    mkdirSync(root, { recursive: true })
    if (name === packageName) {
      for (const file of runtimeModules) writeFileSync(join(root, file), name)
    }
    const main = name.replace(packageName + '-', packageName + '.') + '.node'
    const fields =
      name === packageName
        ? {
            exports: manifest.exports,
            optionalDependencies: Object.fromEntries(nativeNames.map((n) => [n, version])),
          }
        : { main }
    const files = name === packageName ? manifest.files : [main]
    writeFileSync(join(root, 'LICENSE'), readFileSync('LICENSE'))
    for (const file of files) writeFileSync(join(root, file), name)
    writeFileSync(join(root, 'package.json'), JSON.stringify({ name, version, ...fields }))
    pack(name)
  }
  const missing: typeof fetch = async () => new Response(null, { status: 404 })
  const complete: typeof fetch = async (input) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    const pkgName = new URL(url).pathname.split('/')[1]
    assert(pkgName)
    const file = archive(pkgName)
    const integrity = 'sha512-' + createHash('sha512').update(readFileSync(file)).digest('base64')
    return Response.json({ dist: { integrity } })
  }
  const fresh = await pendingTarballs(dir, version, missing)
  assert.deepEqual(fresh, names.map(archive))
  assert.equal(fresh.at(-1), archive(packageName))
  assert.deepEqual(await pendingTarballs(dir, version, complete), [])
  const firstNative = nativeNames[0]
  assert(firstNative)
  const newPlatform = await bootstrapTarballs(dir, version, async (url) => {
    return url === npmRegistry + firstNative ? missing(url) : publishedNpm()
  })
  assert.deepEqual(newPlatform, [{ name: firstNative, file: archive(firstNative) }])
  const replacement = await bootstrapTarballs(dir, version, async (url) =>
    url === npmRegistry + firstNative ? stagedNpm() : publishedNpm(),
  )
  assert.deepEqual(replacement, newPlatform)
  const partial: typeof fetch = (input, init) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    return url.includes(firstNative) ? complete(input, init) : missing(input, init)
  }
  assert.deepEqual(await pendingTarballs(dir, version, partial), fresh.slice(1))
  const conflict: typeof fetch = async (input, init) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    return url.includes('/' + packageName + '/')
      ? Response.json({ dist: { integrity: 'different' } })
      : missing(input, init)
  }
  await assert.rejects(pendingTarballs(dir, version, conflict), /different contents/)
  await assert.rejects(
    pendingTarballs(dir, version, async () => new Response(null, { status: 503 })),
    /Could not verify/,
  )
  rmSync(join(dir, packageName, 'package', 'wasm.workerd.js'))
  pack(packageName)
  await assert.rejects(pendingTarballs(dir, version, missing), /wasm\.workerd\.js/)
  rmSync(join(dir, firstNative, 'package', 'LICENSE'))
  pack(firstNative)
  await assert.rejects(pendingTarballs(dir, version, missing), /Missing LICENSE/)
})

test('crates.io sparse index paths follow the crate name', () => {
  assert.equal(crateIndexUrl('stopdividingbyfour'), 'https://index.crates.io/st/op/stopdividingbyfour')
  assert.equal(crateIndexUrl('example-core'), 'https://index.crates.io/ex/am/example-core')
  assert.equal(crateIndexUrl('a'), 'https://index.crates.io/1/a')
  assert.equal(crateIndexUrl('ab'), 'https://index.crates.io/2/ab')
  assert.equal(crateIndexUrl('Abc'), 'https://index.crates.io/3/a/abc')
})

test('Rust retries skip matching archives and keep new crates and versions in the release', async () => {
  const version = Version.parse('1.2.3')
  const runtime = packageName + '-runtime'
  const archive = (name: Crate) => Buffer.from(name)
  const index: typeof fetch = async (input) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    const name = new URL(url).pathname.split('/').at(-1) as Crate
    assert.equal(url, crateIndexUrl(name))
    if (name === packageName) return new Response(null, { status: 404 })
    const cksum = createHash('sha256').update(archive(name)).digest('hex')
    const versions = name === runtime ? ['1.2.2'] : ['1.2.2', version]
    return new Response(versions.map((vers) => JSON.stringify({ name, vers, cksum, yanked: false })).join('\n'))
  }
  assert.deepEqual(await unpublished(version, archive, index), [runtime, packageName])
  assert.deepEqual(await unpublished(Version.parse('1.2.4'), archive, index), crates)
  assert.deepEqual(await unpublished(Version.parse('1.2.2'), archive, index), [packageName])
  const complete: typeof fetch = async (input) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url
    const name = new URL(url).pathname.split('/').at(-1) as Crate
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
  const version = Version.parse('1.2.3')
  const unusedArchive = () => {
    throw new Error('archive should not be read')
  }
  const yanked: typeof fetch = async () => Response.json({ name: crates[0], vers: version, cksum: '', yanked: true })
  await assert.rejects(unpublished(version, unusedArchive, yanked), /was yanked/)
  const unavailable: typeof fetch = async () => new Response(null, { status: 503 })
  await assert.rejects(unpublished(version, unusedArchive, unavailable), /HTTP 503/)
})

test('writing updates Cargo and Node versions without changing pnpm dependencies', (t) => {
  const { dir, run, next, release, read } = checkout(t)
  type CargoLock = { package: Array<{ name: string; version: string; source?: string }> }
  const before = parse(read('Cargo.lock')) as unknown as CargoLock
  const pnpmLock = read('pnpm-lock.yaml')
  const head = run('git', 'rev-parse', 'HEAD')
  release(next, '--write')
  const { workspace } = parse(read('Cargo.toml')) as unknown as {
    workspace: {
      package: { version: string }
      dependencies: Record<string, { path?: string; version?: string }>
    }
  }
  assert.equal(workspace.package.version, next)
  for (const dep of Object.values(workspace.dependencies)) {
    if (dep.path && dep.version) assert.equal(dep.version, '=' + next)
  }
  const afterLock = parse(read('Cargo.lock')) as unknown as CargoLock
  const versions = new Map(afterLock.package.filter((p) => !p.source).map((p) => [p.name, p.version]))
  for (const name of ['stopdividingbyfour-node', 'stopdividingbyfour-python', 'stopdividingbyfour-wasm'])
    assert.equal(versions.get(name), next)
  const external = (lock: CargoLock) => lock.package.filter((p) => p.source)
  assert.deepEqual(external(afterLock), external(before))
  assert.equal(read('pnpm-lock.yaml'), pnpmLock)
  assert.equal((JSON.parse(read('bindings/node/package.json')) as { version: string }).version, next)
  assert.equal(run('git', 'rev-parse', 'HEAD'), head)
  assert.equal(run('git', 'diff', '--cached', '--name-only'), '')

  for (const name of nativeNames) {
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
  const dir = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-plan-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const output = join(dir, 'output')
  execFileSync(process.execPath, ['.github/scripts/plan.mts'], {
    env: { ...process.env, GITHUB_EVENT_NAME: 'pull_request', GITHUB_OUTPUT: output },
  })
  const lines = readFileSync(output, 'utf8').split('\n')
  assert(lines.includes('package_name=' + packageName))
  const line = lines.find((row) => row.startsWith('tools='))
  assert(line)
  const { tools } = parse(readFileSync('mise.toml', 'utf8')) as unknown as {
    tools: Record<string, string | { version: string }> & { rust: { version: string } }
  }
  const pins = JSON.parse(line.slice('tools='.length)) as Record<string, string>
  for (const name of ['node', 'npm', 'python', 'maturin']) assert.equal(pins[name], tools[name])
  assert.equal(pins.rust, tools.rust.version)
  const minimum = lines.find((row) => row.startsWith('minimum='))
  assert(minimum)
  assert.deepEqual(JSON.parse(minimum.slice('minimum='.length)), {
    rust: '1.89',
    registry: '1.85',
    node: '18',
    python: '3.10',
  })
})
