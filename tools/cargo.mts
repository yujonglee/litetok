import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, relative, sep } from 'node:path'
import {
  createNodesFromFiles,
  DependencyType,
  validateDependency,
  type CreateDependencies,
  type CreateNodes,
  type ProjectConfiguration,
  type RawProjectGraphDependency,
} from '@nx/devkit'
import { metadata, type CargoMetadata, type CargoPackage } from '../.github/scripts/cargo.mts'

export const name = 'litetok-cargo'

export interface CargoPluginOptions {
  testTargetName?: string
  lintTargetName?: string
}

interface CrateRole {
  scope: string
  type: string
  runtime: string
}

const CRATE_ROLES: Record<string, CrateRole> = {
  'litetok-registry': { scope: 'scope:core', type: 'type:data', runtime: 'runtime:nostd' },
  'litetok-core': { scope: 'scope:core', type: 'type:core', runtime: 'runtime:nostd' },
  'litetok-runtime': { scope: 'scope:core', type: 'type:core', runtime: 'runtime:nostd' },
  'litetok-ffi': { scope: 'scope:core', type: 'type:bridge', runtime: 'runtime:std' },
  'litetok-napi': { scope: 'scope:core', type: 'type:bridge', runtime: 'runtime:std' },
  'litetok-pyo3': { scope: 'scope:core', type: 'type:bridge', runtime: 'runtime:std' },
  litetok: { scope: 'scope:core', type: 'type:facade', runtime: 'runtime:std' },
  'litetok-dataset': { scope: 'scope:training', type: 'type:data', runtime: 'runtime:std' },
  'litetok-train': { scope: 'scope:training', type: 'type:app', runtime: 'runtime:std' },
  'litetok-bench': { scope: 'scope:bench', type: 'type:app', runtime: 'runtime:std' },
  'litetok-wasm': { scope: 'scope:bindings', type: 'type:bridge', runtime: 'runtime:nostd' },
}

const BINDING_PACKAGE_ROOTS = new Set(['bindings/node', 'bindings/python'])

const memoryCache = new Map<string, { hash: string; data: CargoMetadata }>()

function toPosix(path: string): string {
  return path.split(sep).join('/')
}

function computeCacheKey(workspaceRoot: string, manifestFiles: readonly string[]): string {
  const hash = createHash('sha256')
  const files = ['Cargo.toml', 'Cargo.lock', ...manifestFiles]
  for (const file of [...new Set(files)].sort()) {
    const abs = join(workspaceRoot, file)
    if (existsSync(abs)) {
      hash.update(file).update('\0').update(readFileSync(abs)).update('\0')
    }
  }
  return hash.digest('hex')
}

function getCachedMetadata(workspaceRoot: string, manifestFiles: readonly string[]): CargoMetadata {
  const hash = computeCacheKey(workspaceRoot, manifestFiles)
  const mem = memoryCache.get(workspaceRoot)
  if (mem && mem.hash === hash) return mem.data

  const useDiskCache = process.env.NX_CACHE_PROJECT_GRAPH !== 'false'
  const cachePath = join(workspaceRoot, '.nx', 'workspace-data', 'litetok-cargo-metadata.json')

  if (useDiskCache && existsSync(cachePath)) {
    try {
      const parsed = JSON.parse(readFileSync(cachePath, 'utf8')) as { hash?: string; data?: CargoMetadata }
      if (parsed.hash === hash && parsed.data) {
        memoryCache.set(workspaceRoot, { hash, data: parsed.data })
        return parsed.data
      }
    } catch {
      // Fall through to recompute metadata on corrupt cache.
    }
  }

  const data = metadata(workspaceRoot)
  memoryCache.set(workspaceRoot, { hash, data })

  if (useDiskCache) {
    try {
      mkdirSync(dirname(cachePath), { recursive: true })
      writeFileSync(cachePath, JSON.stringify({ hash, data }))
    } catch {
      // Disk cache is best-effort.
    }
  }

  return data
}

function tagsForCrate(pkg: CargoPackage): string[] {
  const role = CRATE_ROLES[pkg.name]
  if (!role) {
    throw new Error(
      `tools/cargo.mts: missing CRATE_ROLES entry for Cargo crate "${pkg.name}". ` +
        'Add its scope, type, and runtime tags to CRATE_ROLES.',
    )
  }
  const publishesToCratesIo = pkg.publish === null || pkg.publish.includes('crates-io')
  const releaseTag = publishesToCratesIo ? 'release:crates' : 'release:private'
  return [role.scope, role.type, 'lang:rust', role.runtime, releaseTag]
}

function needsPythonRuntime(pkg: CargoPackage): boolean {
  return pkg.dependencies.some((dep) => dep.name === 'pyo3' || dep.name === 'litetok-pyo3')
}

export const createNodes: CreateNodes<CargoPluginOptions> = [
  '**/Cargo.toml',
  (configFiles, options, context) => {
    const testTargetName = options?.testTargetName ?? 'test'
    const lintTargetName = options?.lintTargetName ?? 'lint'
    const cargoMeta = getCachedMetadata(context.workspaceRoot, configFiles)
    const packagesByManifest = new Map<string, CargoPackage>()

    for (const pkg of cargoMeta.packages) {
      const relManifest = toPosix(relative(cargoMeta.workspace_root, pkg.manifest_path))
      packagesByManifest.set(relManifest, pkg)
    }

    return createNodesFromFiles(
      (configFile) => {
        const pkg = packagesByManifest.get(toPosix(configFile))
        if (!pkg) return {}

        const root = toPosix(relative(cargoMeta.workspace_root, dirname(pkg.manifest_path)))
        const project: ProjectConfiguration = {
          root,
          name: pkg.name,
          metadata: {
            technologies: ['rust'],
          },
        }

        if (!BINDING_PACKAGE_ROOTS.has(root)) {
          project.tags = tagsForCrate(pkg)
        }

        if (root.startsWith('crates/')) {
          const testInputs: NonNullable<ProjectConfiguration['targets']>[string]['inputs'] = [
            'default',
            '^production',
            'rust',
          ]
          if (needsPythonRuntime(pkg)) {
            testInputs.push('pythonRuntime')
          }
          if (pkg.name === 'litetok-bench') {
            testInputs.push('!{projectRoot}/gigatoken/**/*')
          }
          if (pkg.name === 'litetok-train') {
            testInputs.push('!{projectRoot}/scripts/**/*', '!{projectRoot}/data/corpus/**/*')
          }

          project.targets = {
            [testTargetName]: {
              command: `cargo test --locked -p ${pkg.name}`,
              cache: true,
              inputs: testInputs,
            },
            [lintTargetName]: {
              command: `cargo clippy --locked -p ${pkg.name} --all-targets -- -D warnings`,
              cache: true,
              inputs: [...testInputs, { runtime: 'cargo clippy -V' }],
            },
          }
        } else if (root === 'bindings/wasm') {
          project.targets = {
            [lintTargetName]: {
              command: `cargo clippy --locked -p ${pkg.name} --all-targets -- -D warnings`,
              cache: true,
              inputs: ['default', '^production', 'rust', { runtime: 'cargo clippy -V' }],
            },
          }
        }

        return { projects: { [root]: project } }
      },
      configFiles,
      options,
      context,
    )
  },
]

export const createDependencies: CreateDependencies<CargoPluginOptions> = (_options, context) => {
  const manifestFiles = Object.values(context.projects)
    .map((p) => (p.root ? `${p.root}/Cargo.toml` : 'Cargo.toml'))
    .filter((f) => existsSync(join(context.workspaceRoot, f)))

  const cargoMeta = getCachedMetadata(context.workspaceRoot, manifestFiles)
  const projectByRoot = new Map<string, string>()
  for (const [projectName, project] of Object.entries(context.projects)) {
    projectByRoot.set(toPosix(project.root), projectName)
  }

  const dependencies: RawProjectGraphDependency[] = []
  const seen = new Set<string>()

  for (const pkg of cargoMeta.packages) {
    const sourceRoot = toPosix(relative(cargoMeta.workspace_root, dirname(pkg.manifest_path)))
    const sourceProject = projectByRoot.get(sourceRoot)
    if (!sourceProject) continue

    const sourceFile = `${sourceRoot}/Cargo.toml`
    for (const dep of pkg.dependencies) {
      if (!dep.path) continue
      const targetRoot = toPosix(relative(cargoMeta.workspace_root, dep.path))
      const targetProject = projectByRoot.get(targetRoot)
      if (!targetProject || targetProject === sourceProject) continue

      const key = `${sourceProject}->${targetProject}`
      if (seen.has(key)) continue
      seen.add(key)

      const edge: RawProjectGraphDependency = {
        source: sourceProject,
        target: targetProject,
        type: DependencyType.static,
        sourceFile,
      }
      validateDependency(edge, context)
      dependencies.push(edge)
    }
  }

  return dependencies
}
