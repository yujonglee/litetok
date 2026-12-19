import assert from 'node:assert/strict'

export const crates = [
  'litetok-registry', 'litetok-core', 'litetok-runtime', 'litetok-napi', 'litetok-pyo3', 'litetok',
] as const

export const platforms = [
  { target: 'darwin-arm64', triple: 'aarch64-apple-darwin', runner: 'macos-15' },
  { target: 'darwin-x64', triple: 'x86_64-apple-darwin', runner: 'macos-15-intel' },
  { target: 'linux-arm64-gnu', triple: 'aarch64-unknown-linux-gnu', runner: 'ubuntu-24.04-arm' },
  { target: 'linux-x64-gnu', triple: 'x86_64-unknown-linux-gnu', runner: 'ubuntu-24.04' },
  { target: 'win32-x64-msvc', triple: 'x86_64-pc-windows-msvc', runner: 'windows-2025' },
] as const
export type Platform = typeof platforms[number]['target']
export const mainBuilder: Platform = 'linux-x64-gnu'
export const nativeNames = platforms.map(({ target }) => 'litetok-' + target)
export const names = [...nativeNames, 'litetok']

export function stable(version: unknown): asserts version is string {
  assert(typeof version === 'string' && /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version),
    'Expected a stable version X.Y.Z')
}

export function checkReleaseTag(version: string, env: NodeJS.ProcessEnv) {
  stable(version)
  assert.equal(env.GITHUB_EVENT_NAME, 'push', 'Publishing requires a tag push')
  assert.equal(env.GITHUB_REF, 'refs/tags/v' + version, 'Tag must match the release version')
}
