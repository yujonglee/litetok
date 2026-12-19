import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, sep } from 'node:path'
import type { Tree } from '@nx/devkit'
import { VersionActions } from 'nx/release'
import semver from 'semver'
import { z } from 'zod'
import { crates, Version } from '../.github/scripts/catalog.mts'
import { files, loader, manifests, nodeManifest, pin } from '../.github/scripts/manifests.mts'

export default class WorkspaceVersion extends VersionActions {
  validManifestFilenames = ['Cargo.toml']
  override excludeManifestsFromFormatting = true

  async readCurrentVersionFromSourceManifest() {
    return { currentVersion: manifests().version, manifestPath: 'Cargo.toml' }
  }

  async readCurrentVersionFromRegistry() {
    return null
  }
  async readCurrentVersionOfDependency() {
    return { currentVersion: null, dependencyCollection: null }
  }
  async updateProjectDependencies() {
    return []
  }

  async updateProjectVersion(tree: Tree, specifier: string) {
    const clean = () =>
      assert(
        !execFileSync('git', ['status', '--porcelain', '--', ...files], { encoding: 'utf8' }),
        'Commit or stash pending version file changes first',
      )
    clean()
    const { version, source, cargo, node, binding } = manifests()
    const next = Version.parse(specifier)
    assert(semver.gt(next, version), 'Expected a stable version greater than ' + version)
    const dir = mkdtempSync(join(tmpdir(), 'litetok-release-'))
    try {
      execFileSync('git', ['checkout-index', '--all', '--prefix=' + dir + sep])
      cargo.workspace.package.version = next
      for (const name of crates) pin(cargo, name).version = '=' + next
      writeFileSync(
        join(dir, 'Cargo.toml'),
        source
          .replace('version = "' + version + '"', 'version = "' + next + '"')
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
      const pkg = z.object({ version: z.string() }).passthrough().parse(JSON.parse(readFileSync(packagePath, 'utf8')))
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
