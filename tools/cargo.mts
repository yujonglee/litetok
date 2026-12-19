import { execFileSync } from 'node:child_process'
import { dirname, relative, sep } from 'node:path'
import type { CreateNodes, ProjectConfiguration } from '@nx/devkit'

interface CargoMetadata {
  workspace_root: string
  target_directory: string
  packages: {
    name: string
    version: string
    publish: string[] | null
    manifest_path: string
    dependencies: { name: string, path?: string }[]
  }[]
}

export function metadata(cwd = process.cwd()): CargoMetadata {
  return JSON.parse(execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1', '--locked'],
    { cwd, encoding: 'utf8' }))
}

export const createNodes: CreateNodes = [
  '**/Cargo.toml',
  (_, __, { workspaceRoot }) => {
    const { packages, workspace_root } = metadata(workspaceRoot)
    const projects = packages.map(({ name, dependencies, manifest_path }) => {
      const root = relative(workspace_root, dirname(manifest_path)).split(sep).join('/')
      const deps = new Set(dependencies.filter(dep => dep.path).map(dep => dep.name))
      const project: ProjectConfiguration = { root, name, implicitDependencies: ['litetok-workspace', ...deps] }
      if (root.startsWith('crates/')) {
        project.targets = { test: {
          command: 'cargo test --locked -p ' + name,
          cache: true,
          inputs: ['default', '^default', 'rust', { runtime: 'python --version' }],
        } }
      }
      return [root, project] as const
    })
    return [['Cargo.toml', { projects: Object.fromEntries(projects) }]]
  },
]
