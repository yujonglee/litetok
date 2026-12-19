const { execFileSync } = require('node:child_process')
const { dirname, relative, sep } = require('node:path')

exports.createNodes = [
  '**/Cargo.toml',
  () => {
    const { packages, workspace_root } = JSON.parse(execFileSync('cargo', [
      'metadata', '--no-deps', '--format-version', '1', '--locked',
    ]))
    const projects = packages.map(({ name, dependencies, manifest_path }) => {
      const root = relative(workspace_root, dirname(manifest_path)).split(sep).join('/')
      const deps = new Set(dependencies.filter(dep => dep.path).map(dep => dep.name))
      const targets = root.startsWith('crates/')
        ? { test: { command: 'cargo test --locked -p ' + name } }
        : {}
      return [root, { name, targets, implicitDependencies: ['litetok-workspace', ...deps] }]
    })
    return [['Cargo.toml', { projects: Object.fromEntries(projects) }]]
  },
]
