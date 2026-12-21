import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, sep } from 'node:path'
import type { Tree } from '@nx/devkit'
import { VersionActions } from 'nx/release'
import { z } from 'zod'
import { crates } from './lib/catalog.mts'
import { files, loader, manifests, nodeManifest, pin } from './lib/manifests.mts'
import { parseNextVersion } from './release-version.mts'

export default class WorkspaceVersion extends VersionActions {
  override validManifestFilenames = ['Cargo.toml', 'package.json', 'pyproject.toml']
  override excludeManifestsFromFormatting = true

  override async readCurrentVersionFromSourceManifest() {
    return { currentVersion: manifests().version, manifestPath: 'Cargo.toml' }
  }

  override async readCurrentVersionFromRegistry() {
    return null
  }
  override async readCurrentVersionOfDependency() {
    return { currentVersion: null, dependencyCollection: null }
  }
  override async updateProjectDependencies() {
    return []
  }

  override async updateProjectVersion(tree: Tree, specifier: string) {
    const { version, source, cargo, node, binding } = manifests()
    const next = parseNextVersion(specifier, version)
    const stagedCargo = tree.exists('Cargo.toml') ? tree.read('Cargo.toml', 'utf8') : null
    if (stagedCargo?.includes(`[workspace.package]\nversion = "${next}"`)) {
      return []
    }

    const clean = () =>
      assert(
        !execFileSync('git', ['status', '--porcelain', '--', ...files], { encoding: 'utf8' }),
        'Commit or stash pending version file changes first',
      )
    clean()
    const dir = mkdtempSync(join(tmpdir(), 'stopdividingbyfour-release-'))
    try {
      execFileSync('git', ['checkout-index', '--all', '--prefix=' + dir + sep])
      cargo.workspace.package.version = next
      for (const name of crates) pin(cargo, name).version = '=' + next
      writeFileSync(
        join(dir, 'Cargo.toml'),
        source
          .replace('[workspace.package]\nversion = "' + version + '"', '[workspace.package]\nversion = "' + next + '"')
          .replaceAll('version = "=' + version + '"', 'version = "=' + next + '"'),
      )
      writeFileSync(
        join(dir, loader),
        binding
          .replaceAll(`bindingPackageVersion !== '${version}'`, `bindingPackageVersion !== '${next}'`)
          .replaceAll(`expected ${version} but got`, `expected ${next} but got`),
      )
      execFileSync('cargo', ['update', '--workspace', '--quiet'], { cwd: dir })
      const packagePath = join(dir, nodeManifest)
      const pkg = z.looseObject({ version: z.string() }).parse(JSON.parse(readFileSync(packagePath, 'utf8')))
      pkg.version = next
      writeFileSync(packagePath, JSON.stringify(pkg, null, 2) + '\n')
      const updated = manifests(dir)
      assert.deepEqual(updated.cargo, cargo, 'Only the workspace version and local pins may change')
      assert.deepEqual(updated.node, { ...node, version: next })
      clean()
      for (const file of files) tree.write(file, readFileSync(join(dir, file)))
      return ['Synchronized Cargo, PyPI, and npm at ' + next]
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  }
}
