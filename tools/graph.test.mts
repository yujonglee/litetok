import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import type { ProjectGraph } from '@nx/devkit'
import { crates } from './lib/catalog.mts'
import { REQUIRED_TAG_PREFIXES, TAG_SCHEMAS } from './lib/tags.mts'

function projects(...filters: string[]): string[] {
  return JSON.parse(execFileSync('pnpm', ['nx', 'show', 'projects', ...filters, '--json'], { encoding: 'utf8' }))
}

function affected(file: string, ...filters: string[]): string[] {
  return projects('--affected', '--files=' + file, ...filters)
}

function projectGraph(): ProjectGraph {
  const dir = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-graph-'))
  const file = join(dir, 'graph.json')
  try {
    execFileSync('pnpm', ['nx', 'graph', '--file=' + file], { stdio: 'pipe' })
    return (JSON.parse(readFileSync(file, 'utf8')) as { graph: ProjectGraph }).graph
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

const graph = projectGraph()

test('a Python binding edit only selects the Python and docs test targets', () => {
  assert.deepEqual(affected('bindings/python/src/lib.rs', '--with-target=test').toSorted(), [
    '@stopdividingbyfour/docs',
    'stopdividingbyfour-python',
  ])
})

test('workspace tooling edits do not select unrelated binding tests', () => {
  assert.deepEqual(affected('tools/release.mts', '--with-target=test'), [])
})

test('the npm package consumes the WASM build', () => {
  assert(affected('bindings/wasm/src/lib.rs').includes('stopdividingbyfour-node'))
})

test('the docs and both bindings consume registry data', () => {
  const projects = affected('crates/stopdividingbyfour-registry/tokenizers/llama3/generated/model.toml')
  for (const name of ['@stopdividingbyfour/docs', 'stopdividingbyfour-python', 'stopdividingbyfour-node'])
    assert(projects.includes(name), name)
})

test('the server Worker build consumes everything its container image is built from', () => {
  for (const file of [
    'apps/server/Dockerfile',
    'apps/server/src/main.rs',
    'crates/stopdividingbyfour-core/src/lib.rs',
    'Cargo.lock',
  ])
    assert(affected(file, '--with-target=build').includes('@stopdividingbyfour/server-worker'), file)
})

test('the docs consume the training corpus and its labels', () => {
  for (const file of ['corpus/json.jsonl', 'labels/llama3.json'])
    assert(affected('crates/stopdividingbyfour-train/data/' + file).includes('@stopdividingbyfour/docs'), file)
})

test('shared fixtures and the snapshot example select the tests that consume them', () => {
  for (const [file, project] of Object.entries({
    'crates/stopdividingbyfour-providers/tests/requests.json': 'stopdividingbyfour-ffi',
    'apps/registry/public/v1/latest.json': 'stopdividingbyfour-providers',
    'crates/stopdividingbyfour-runtime/examples/snapshot.rs': '@stopdividingbyfour/registry-worker',
  })) {
    assert(affected(file, '--with-target=test').includes(project), `expected ${file} to affect ${project}:test`)
  }
})

test('SDK registry defaults select the registry Worker in the registry workflow', () => {
  for (const file of [
    'bindings/node/registry.js',
    'bindings/node/build-types.js',
    'crates/stopdividingbyfour-providers/src/registry.rs',
    'crates/stopdividingbyfour-registry/src/snapshot.rs',
  ]) {
    assert(affected(file, '--projects=tag:scope:registry').includes('@stopdividingbyfour/registry-worker'), file)
  }
})

test('only explicit generation writes the public Node declarations', () => {
  const targets = graph.nodes['stopdividingbyfour-node']!.data.targets!
  assert.ok(!targets['build:node']?.outputs?.includes('{projectRoot}/index.d.ts'))
  for (const target of ['generate-types', 'check-generated-types']) {
    assert.ok(targets[target]?.dependsOn?.includes('build:node'))
  }
})

test('provider schema edits select both binding type checks', () => {
  for (const file of ['src/responses.rs', 'codegen/request-schema.rs']) {
    assert.deepEqual(
      affected('crates/stopdividingbyfour-providers/' + file, '--with-target=check-generated-types').toSorted(),
      ['stopdividingbyfour-node', 'stopdividingbyfour-python'],
    )
  }
})

test('the runtime enables exact and snapshot for both Clippy and tests', () => {
  const targets = graph.nodes['stopdividingbyfour-runtime']?.data.targets
  assert.match(targets?.lint?.options?.command, / --features exact,snapshot -- -D warnings$/)
  assert.match(targets?.test?.options?.command, / --features exact,snapshot$/)
})

test('a shared Cargo.lock change reaches Rust crate tests, the registry Worker and both bindings', () => {
  const projects = affected('Cargo.lock')
  assert(projects.includes('stopdividingbyfour-node'))
  assert(projects.includes('stopdividingbyfour-python'))

  const testProjects = affected('Cargo.lock', '--with-target=test')
  for (const name of [
    '@stopdividingbyfour/registry-worker',
    'stopdividingbyfour-core',
    'stopdividingbyfour-runtime',
    'stopdividingbyfour-bench',
    'stopdividingbyfour-train',
    'stopdividingbyfour-server',
    'stopdividingbyfour-tokenizers',
    'stopdividingbyfour-node',
  ]) {
    assert(testProjects.includes(name), `expected ${name}:test to be affected by Cargo.lock`)
  }
})

test('every Nx project carries all five closed architectural tag dimensions', () => {
  const projects = Object.entries(graph.nodes)
  assert(projects.length > 0)
  for (const [name, node] of projects) {
    const tags = node.data.tags ?? []
    assert.equal(tags.includes('type:app'), node.type === 'app', `${name} type:app tag must match project type`)
    for (const prefix of REQUIRED_TAG_PREFIXES) {
      const matches = tags.filter((tag) => tag.startsWith(prefix))
      assert.equal(matches.length, 1, `${name} must have exactly one ${prefix}* tag, got: ${JSON.stringify(tags)}`)
      const schema = TAG_SCHEMAS[prefix]
      const parsed = schema.safeParse(matches[0])
      assert(parsed.success, `${name} has invalid ${prefix}* tag: ${matches[0]}`)
    }
  }
})

test('inter-crate Cargo dependencies are static edges in the project graph', () => {
  const runtimeDeps = graph.dependencies['stopdividingbyfour-runtime'] ?? []
  const coreEdge = runtimeDeps.find((dep) => dep.target === 'stopdividingbyfour-core')
  assert(coreEdge, 'expected stopdividingbyfour-runtime -> stopdividingbyfour-core edge')
  assert.equal(coreEdge.type, 'static')
  assert.deepEqual(graph.nodes['stopdividingbyfour-runtime']?.data.implicitDependencies ?? [], [])
})

test('tag:release:crates matches the release catalog crate list', () => {
  const tagged = projects('--projects=tag:release:crates')
  assert.deepEqual(new Set(tagged), new Set(crates))
})

test('workflow selectors each identify a single project at the expected root', () => {
  const nodes = Object.values(graph.nodes)
  for (const [tag, root] of Object.entries({
    'scope:workspace': '.',
    'scope:docs': 'apps/docs',
    'release:npm': 'bindings/node',
    'release:pypi': 'bindings/python',
  })) {
    const matches = nodes.filter(({ data }) => data.tags?.includes(tag))
    assert.deepEqual(
      matches.map(({ data }) => data.root),
      [root],
      tag,
    )
  }
})

test('only docs Worker targets depend on DOCS_WORKER_NAME', () => {
  for (const target of ['cf-types', 'verify-worker']) {
    const consumers = Object.values(graph.nodes).filter(({ data }) =>
      data.targets?.[target]?.inputs?.some(
        (input) => typeof input === 'object' && 'env' in input && input.env === 'DOCS_WORKER_NAME',
      ),
    )
    assert.deepEqual(
      consumers.map(({ name }) => name),
      ['@stopdividingbyfour/docs'],
    )
  }
})

test('server Worker forwards --secrets-file to a single deploy command', () => {
  const deploy = graph.nodes['@stopdividingbyfour/server-worker']?.data.targets?.deploy
  assert(deploy)
  assert.equal(deploy.executor, 'nx:run-commands')
  assert.deepEqual(deploy.dependsOn, ['build', 'verify-worker'])
  assert.equal(deploy.options?.parallel, false)
  assert.deepEqual(deploy.options?.commands, ['cf deploy --prebuilt'])
  assert.equal(deploy.options?.forwardAllArgs, true)
})

test('cloudflare plugin infers Worker and D1 targets for @stopdividingbyfour/docs', () => {
  const targets = graph.nodes['@stopdividingbyfour/docs']?.data.targets
  assert(targets)
  for (const target of ['cf-types', 'migrate', 'migrate-local', 'verify-worker', 'deploy']) {
    assert(targets[target], `expected inferred target @stopdividingbyfour/docs:${target}`)
    assert.equal(targets[target].executor, 'nx:run-commands', target)
  }

  const deploy = targets.deploy
  assert(deploy)
  assert.deepEqual(deploy.dependsOn, ['build', 'verify-worker'])
  assert.equal(deploy.options?.parallel, false)
  assert.equal(deploy.options?.commands?.length, 2)
  assert.match(
    deploy.options?.commands?.[0] ?? '',
    /^cf d1 migrations apply \S+ --dir drizzle --pattern "drizzle\/\*\/migration\.sql"$/,
  )
  assert.equal(deploy.options?.commands?.[1], 'cf deploy --prebuilt')
  assert.match(
    targets['migrate-local']?.options?.command ?? '',
    /^cf d1 migrations apply \S+ --local --dir drizzle --pattern "drizzle\/\*\/migration\.sql"$/,
  )
})

test('cloudflare plugin edits mark @stopdividingbyfour/docs as affected', () => {
  assert(affected('tools/cloudflare.mts', '--projects=tag:scope:docs').includes('@stopdividingbyfour/docs'))
})
