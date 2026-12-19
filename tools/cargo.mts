import { dirname, relative, sep } from 'node:path'
import type { CreateNodes, ProjectConfiguration } from '@nx/devkit'
import { metadata } from '../.github/scripts/cargo.mts'

export const createNodes: CreateNodes = [
  '**/Cargo.toml',
  (_, __, { workspaceRoot }) => {
    const { packages, workspace_root } = metadata(workspaceRoot)
    const projects = packages.map(({ name, dependencies, manifest_path }) => {
      const root = relative(workspace_root, dirname(manifest_path)).split(sep).join('/')
      const deps = new Set(dependencies.filter((dep) => dep.path).map((dep) => dep.name))
      const project: ProjectConfiguration = { root, name, implicitDependencies: [...deps] }
      if (root.startsWith('crates/')) {
        project.targets = {
          test: {
            command: 'cargo test --locked -p ' + name,
            cache: true,
            inputs: ['default', '^default', 'rust', { runtime: 'python --version' }],
          },
        }
      }
      return [root, project] as const
    })
    return [['Cargo.toml', { projects: Object.fromEntries(projects) }]]
  },
]
