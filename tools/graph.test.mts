import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { crates } from './lib/catalog.mts'
import { REQUIRED_TAG_PREFIXES, TAG_SCHEMAS } from './lib/tags.mts'

interface GraphNode {
  type: string
  data: {
    root: string
    tags?: string[]
    implicitDependencies?: string[]
  }
}

interface GraphEdge {
  source: string
  target: string
  type: string
}

interface ProjectGraph {
  nodes: Record<string, GraphNode>
  dependencies: Record<string, GraphEdge[]>
}

function nxJson<T = string[]>(...args: string[]): T {
  return JSON.parse(execFileSync('pnpm', ['nx', ...args, '--json'], { encoding: 'utf8' })) as T
}

function affected(file: string, ...filters: string[]): string[] {
  return nxJson<string[]>('show', 'projects', '--affected', '--files=' + file, ...filters)
}

function projectGraph(): ProjectGraph {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-graph-'))
  const file = join(dir, 'graph.json')
  try {
    execFileSync('pnpm', ['nx', 'graph', '--file=' + file], { stdio: 'pipe' })
    return (JSON.parse(readFileSync(file, 'utf8')) as { graph: ProjectGraph }).graph
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

test('a Python binding edit only selects the Python test target', () => {
  assert.deepEqual(affected('bindings/python/src/lib.rs', '--with-target=test'), ['litetok-python'])
})

test('workspace tooling edits do not select unrelated binding tests', () => {
  assert.deepEqual(affected('tools/release.mts', '--with-target=test'), [])
})

test('the npm package consumes the WASM build', () => {
  assert(affected('bindings/wasm/src/lib.rs').includes('litetok-node'))
})

test('the docs and both bindings consume registry data', () => {
  const projects = affected('crates/litetok-registry/tokenizers/llama3/generated/model.toml')
  for (const name of ['litetok-docs', 'litetok-python', 'litetok-node']) assert(projects.includes(name), name)
})

test('a shared Cargo.lock change reaches Rust crate tests and both bindings', () => {
  const projects = affected('Cargo.lock')
  assert(projects.includes('litetok-node'))
  assert(projects.includes('litetok-python'))

  const testProjects = affected('Cargo.lock', '--with-target=test')
  for (const name of ['litetok-core', 'litetok-runtime', 'litetok-bench', 'litetok-train', 'litetok-node']) {
    assert(testProjects.includes(name), `expected ${name}:test to be affected by Cargo.lock`)
  }
})

test('every Nx project carries all five closed architectural tag dimensions', () => {
  const graph = projectGraph()
  const names = Object.keys(graph.nodes)
  assert.equal(names.length, 19)
  for (const name of names) {
    const node = graph.nodes[name]
    assert(node)
    const tags = node.data.tags ?? []
    for (const prefix of REQUIRED_TAG_PREFIXES) {
      const matches = tags.filter((tag) => tag.startsWith(prefix))
      assert.equal(matches.length, 1, `${name} must have exactly one ${prefix}* tag, got: ${JSON.stringify(tags)}`)
      const schema = TAG_SCHEMAS[prefix]
      const parsed = schema.safeParse(matches[0])
      assert(parsed.success, `${name} has invalid ${prefix}* tag: ${matches[0]}`)
    }
  }
})

test('application projects have projectType application in the project graph', () => {
  const graph = projectGraph()
  for (const app of ['litetok-docs', 'litetok-bench', 'litetok-train']) {
    assert.equal(graph.nodes[app]?.type, 'app', `expected ${app} to have graph node type "app"`)
  }
})

test('inter-crate Cargo dependencies are static edges in the project graph', () => {
  const graph = projectGraph()
  const runtimeDeps = graph.dependencies['litetok-runtime'] ?? []
  const coreEdge = runtimeDeps.find((dep) => dep.target === 'litetok-core')
  assert(coreEdge, 'expected litetok-runtime -> litetok-core edge')
  assert.equal(coreEdge.type, 'static')
  assert.deepEqual(graph.nodes['litetok-runtime']?.data.implicitDependencies ?? [], [])
})

test('tag:release:crates matches the release catalog crate list', () => {
  const tagged = nxJson<string[]>('show', 'projects', '--projects=tag:release:crates')
  assert.deepEqual(new Set(tagged), new Set(crates))
})

test('workflow selectors each identify a single project at the expected root', () => {
  const nodes = Object.values(projectGraph().nodes)
  for (const [tag, root] of Object.entries({
    'scope:workspace': '.',
    'scope:docs': 'docs',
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

test('cloudflare plugin infers Worker and D1 targets for litetok-docs', () => {
  const project = nxJson<{
    targets: Record<
      string,
      {
        executor?: string
        dependsOn?: string[]
        options?: { command?: string; commands?: string[]; parallel?: boolean }
      }
    >
  }>('show', 'project', 'litetok-docs')
  for (const target of ['cf-types', 'migrate', 'migrate-local', 'verify-worker', 'deploy']) {
    assert(project.targets[target], `expected inferred target litetok-docs:${target}`)
    assert.equal(project.targets[target].executor, 'nx:run-commands', target)
  }

  const deploy = project.targets.deploy
  assert(deploy)
  assert.deepEqual(deploy.dependsOn, ['build', 'verify-worker'])
  assert.equal(deploy.options?.parallel, false)
  assert.equal(deploy.options?.commands?.length, 2)
  assert.match(deploy.options?.commands?.[0] ?? '', /^cf d1 migrations apply /)
  assert.equal(deploy.options?.commands?.[1], 'cf deploy --prebuilt')
})

test('cloudflare plugin edits mark litetok-docs as affected', () => {
  assert(affected('tools/cloudflare.mts', '--projects=tag:scope:docs').includes('litetok-docs'))
})
