import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { crates } from '../.github/scripts/catalog.mts'

function nxJson(...args) {
  return JSON.parse(execFileSync('npx', ['nx', ...args, '--json'], { encoding: 'utf8' }))
}

function affected(file, ...filters) {
  return nxJson('show', 'projects', '--affected', '--files=' + file, ...filters)
}

function projectGraph() {
  const dir = mkdtempSync(join(tmpdir(), 'litetok-graph-'))
  const file = join(dir, 'graph.json')
  try {
    execFileSync('npx', ['nx', 'graph', '--file=' + file], { stdio: 'pipe' })
    return JSON.parse(readFileSync(file, 'utf8')).graph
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

test('a shared dependency change reaches both bindings', () => {
  const projects = affected('Cargo.lock')
  assert(projects.includes('litetok-node'))
  assert(projects.includes('litetok-python'))
})

test('every Nx project carries all five architectural tag dimensions', () => {
  const graph = projectGraph()
  const requiredPrefixes = ['scope:', 'type:', 'lang:', 'runtime:', 'release:']
  const names = Object.keys(graph.nodes)
  assert.equal(names.length, 17)
  for (const name of names) {
    const tags = graph.nodes[name].data.tags ?? []
    for (const prefix of requiredPrefixes) {
      const matches = tags.filter((tag) => tag.startsWith(prefix))
      assert.equal(matches.length, 1, `${name} must have exactly one ${prefix}* tag, got: ${JSON.stringify(tags)}`)
    }
  }
})

test('inter-crate Cargo dependencies are static edges in the project graph', () => {
  const graph = projectGraph()
  const runtimeDeps = graph.dependencies['litetok-runtime'] ?? []
  const coreEdge = runtimeDeps.find((dep) => dep.target === 'litetok-core')
  assert(coreEdge, 'expected litetok-runtime -> litetok-core edge')
  assert.equal(coreEdge.type, 'static')
  assert.deepEqual(graph.nodes['litetok-runtime'].data.implicitDependencies ?? [], [])
})

test('tag:release:crates matches the release catalog crate list', () => {
  const tagged = nxJson('show', 'projects', '--projects=tag:release:crates')
  assert.deepEqual(new Set(tagged), new Set(crates))
})
