import assert from 'node:assert/strict'
import { z } from 'zod'

export const Version = z
  .string()
  .regex(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/, 'Expected a stable version X.Y.Z')
  .brand<'Version'>()
export type Version = z.infer<typeof Version>

// Public registry names are independent of the repository and private Nx project names.
export const packageName = 'stopdividingbyfour'
export const npmRegistry = 'https://registry.npmjs.org/'
export const wasmFile = `${packageName}.wasm`
export const crates = [
  `${packageName}-registry`,
  `${packageName}-text`,
  `${packageName}-core`,
  `${packageName}-runtime`,
  `${packageName}-providers`,
  `${packageName}-napi`,
  `${packageName}-pyo3`,
  packageName,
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
export const nativeName = (target: Platform) => `${packageName}-${target}` as const
export const nativeBinary = (target: Platform) => `${packageName}.${target}.node`
export const nativeNames = platforms.map(({ target }) => nativeName(target))
export const names = [...nativeNames, packageName]
export type PackageName = (typeof names)[number]

export function checkReleaseTag(version: Version, env: NodeJS.ProcessEnv) {
  assert.equal(env.GITHUB_EVENT_NAME, 'push', 'Publishing requires a tag push')
  assert.equal(env.GITHUB_REF, 'refs/tags/v' + version, 'Tag must match the release version')
}
