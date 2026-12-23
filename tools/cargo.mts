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
import { z } from 'zod'
import { CargoMetadataSchema, metadata, type CargoMetadata, type CargoPackage } from './lib/cargo.mts'
import type { CrateNxMetadata, ReleaseTag } from './lib/tags.mts'

export const name = 'stopdividingbyfour-cargo'

export interface CargoPluginOptions {
  testTargetName?: string
  lintTargetName?: string
}

const CACHE_VERSION = 3

const DiskCacheSchema = z.object({
  version: z.literal(CACHE_VERSION),
  hash: z.string(),
  data: CargoMetadataSchema,
})

const memoryCache = new Map<string, { hash: string; data: CargoMetadata }>()

function toPosix(path: string): string {
  return path.split(sep).join('/')
}

function normalizeManifestPath(file: string): string {
  const posix = toPosix(file)
  return posix.startsWith('./') ? posix.slice(2) : posix
}

function computeCacheKey(workspaceRoot: string, manifestFiles: readonly string[]): string {
  const hash = createHash('sha256')
  const files = ['Cargo.toml', 'Cargo.lock', ...manifestFiles.map(normalizeManifestPath)]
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
  const cachePath = join(workspaceRoot, '.nx/workspace-data/stopdividingbyfour-cargo-metadata.json')

  if (useDiskCache && existsSync(cachePath)) {
    try {
      const parsed = DiskCacheSchema.safeParse(JSON.parse(readFileSync(cachePath, 'utf8')))
      if (parsed.success && parsed.data.hash === hash) {
        memoryCache.set(workspaceRoot, { hash, data: parsed.data.data })
        return parsed.data.data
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
      writeFileSync(cachePath, JSON.stringify({ version: CACHE_VERSION, hash, data }))
    } catch {
      // Disk cache is best-effort.
    }
  }

  return data
}

function tagsForCrate(pkg: CargoPackage, nxMeta: CrateNxMetadata): string[] {
  const publishesToCratesIo = pkg.publish === null || pkg.publish.includes('crates-io')
  const releaseTag: ReleaseTag = publishesToCratesIo ? 'release:crates' : 'release:private'
  return [nxMeta.scope, nxMeta.type, 'lang:rust', nxMeta.runtime, releaseTag]
}

function needsPythonRuntime(pkg: CargoPackage): boolean {
  return pkg.dependencies.some((dep) => dep.name === 'pyo3' || dep.name === 'stopdividingbyfour-pyo3')
}

function hasTests(pkg: CargoPackage): boolean {
  return pkg.targets.some((t) => t.test || t.doctest)
}

export const createNodes: CreateNodes<CargoPluginOptions> = [
  '**/Cargo.toml',
  (configFiles, options, context) => {
    const testTargetName = options?.testTargetName ?? 'test'
    const lintTargetName = options?.lintTargetName ?? 'lint'
    const cargoMeta = getCachedMetadata(context.workspaceRoot, configFiles)
    const packagesByManifest = new Map<string, CargoPackage>()

    for (const pkg of cargoMeta.packages) {
      const relManifest = normalizeManifestPath(relative(cargoMeta.workspace_root, pkg.manifest_path))
      packagesByManifest.set(relManifest, pkg)
    }

    return createNodesFromFiles(
      (configFile) => {
        const pkg = packagesByManifest.get(normalizeManifestPath(configFile))
        if (!pkg) return {}

        const root = toPosix(relative(cargoMeta.workspace_root, dirname(pkg.manifest_path)))
        const nxMeta = pkg.metadata?.nx
        const hasProjectJson = existsSync(join(context.workspaceRoot, root, 'project.json'))

        const project: ProjectConfiguration = {
          root,
          name: pkg.name,
          metadata: {
            technologies: ['rust'],
          },
        }

        if (nxMeta) {
          project.projectType = nxMeta.type === 'type:app' ? 'application' : 'library'
          project.tags = tagsForCrate(pkg, nxMeta)
        } else if (!hasProjectJson) {
          throw new Error(
            `tools/cargo.mts: missing [package.metadata.nx] for Cargo crate "${pkg.name}" (${root}/Cargo.toml). ` +
              'Declare scope, type, and runtime under [package.metadata.nx] or define tags in project.json.',
          )
        }

        if (nxMeta) {
          const baseInputs: NonNullable<ProjectConfiguration['targets']>[string]['inputs'] = [
            'default',
            '^production',
            'rust',
          ]
          if (needsPythonRuntime(pkg)) {
            baseInputs.push('pythonRuntime')
          }
          if (nxMeta.testInputs) {
            baseInputs.push(...nxMeta.testInputs)
          }
          const features = nxMeta.testFeatures?.length ? ` --features ${nxMeta.testFeatures.join(',')}` : ''

          const targets: NonNullable<ProjectConfiguration['targets']> = {
            [lintTargetName]: {
              command: `cargo clippy --locked -p ${pkg.name} --all-targets${features} -- -D warnings`,
              cache: true,
              inputs: [...baseInputs, { runtime: 'cargo clippy -V' }],
              metadata: {
                technologies: ['rust'],
                description: `Run clippy on ${pkg.name}`,
              },
            },
          }

          if (hasTests(pkg)) {
            targets[testTargetName] = {
              command: `cargo test --locked -p ${pkg.name}${features}`,
              cache: true,
              inputs: baseInputs,
              metadata: {
                technologies: ['rust'],
                description: `Run cargo tests for ${pkg.name}`,
              },
            }
          }

          project.targets = targets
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
    .map((p) => (p.root && p.root !== '.' ? `${toPosix(p.root)}/Cargo.toml` : 'Cargo.toml'))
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

    const sourceFile = normalizeManifestPath(relative(cargoMeta.workspace_root, pkg.manifest_path))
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
