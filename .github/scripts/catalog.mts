import assert from 'node:assert/strict'
import semver from 'semver'
import { z } from 'zod'

export const Version = z
  .string()
  .regex(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/, 'Expected a stable version X.Y.Z')
  .brand<'Version'>()
export type Version = z.infer<typeof Version>

export function parseNextVersion(specifier: string, current: Version): Version {
  const next = Version.parse(specifier)
  assert(semver.gt(next, current), 'Expected a stable version greater than ' + current)
  return next
}

export const crates = [
  'litetok-registry',
  'litetok-core',
  'litetok-runtime',
  'litetok-napi',
  'litetok-pyo3',
  'litetok',
] as const
export type Crate = (typeof crates)[number]

export const platforms = [
  { target: 'darwin-arm64', triple: 'aarch64-apple-darwin', runner: 'macos-15' },
  { target: 'darwin-x64', triple: 'x86_64-apple-darwin', runner: 'macos-15-intel' },
  { target: 'linux-arm64-gnu', triple: 'aarch64-unknown-linux-gnu', runner: 'ubuntu-24.04-arm' },
  { target: 'linux-x64-gnu', triple: 'x86_64-unknown-linux-gnu', runner: 'ubuntu-24.04' },
  { target: 'win32-x64-msvc', triple: 'x86_64-pc-windows-msvc', runner: 'windows-2025' },
] as const
export const Platform = z.literal(platforms.map(({ target }) => target))
export type Platform = z.infer<typeof Platform>
export const mainBuilder: Platform = 'linux-x64-gnu'
export const nativeNames = platforms.map(({ target }) => `litetok-${target}` as const)
export const names = [...nativeNames, 'litetok' as const]
export type PackageName = (typeof names)[number]

export function checkReleaseTag(version: Version, env: NodeJS.ProcessEnv) {
  assert.equal(env.GITHUB_EVENT_NAME, 'push', 'Publishing requires a tag push')
  assert.equal(env.GITHUB_REF, 'refs/tags/v' + version, 'Tag must match the release version')
}
