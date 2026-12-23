import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { appendFileSync, readFileSync } from 'node:fs'
import { parse } from 'smol-toml'
import { z } from 'zod'
import {
  checkReleaseTag,
  mainBuilder,
  nativeName,
  packageName,
  Platform,
  platforms,
  Version,
} from '../../tools/lib/catalog.mts'
import { manifests } from '../../tools/lib/manifests.mts'

const Mise = z.object({
  tools: z.object({
    node: Version,
    npm: Version,
    pnpm: Version,
    python: Version,
    maturin: Version,
    rust: z.object({ version: Version }),
  }),
})

export function plan(env: NodeJS.ProcessEnv, onMain: () => void) {
  const { version, cargo, node, python } = manifests()
  const { target: sizeTarget } = z
    .object({ target: Platform })
    .parse(parse(readFileSync('tools/size/size.toml', 'utf8')))
  const sizePlatform = platforms.find((p) => p.target === sizeTarget)
  assert(sizePlatform, `Unknown size target platform: ${sizeTarget}`)
  let builders = [...platforms]
  switch (env.GITHUB_EVENT_NAME) {
    case 'push':
      if (env.SIZE_ONLY === 'true' && env.GITHUB_REF === 'refs/heads/main') {
        builders = platforms.filter(({ target }) => target === mainBuilder || target === sizeTarget)
        break
      }
      checkReleaseTag(version, env)
      onMain()
      break
    case 'workflow_dispatch':
      assert(
        env.GITHUB_REF === 'refs/heads/main' && env.CONFIRM === version,
        'Confirm the current version on main for PyPI only',
      )
      break
    case 'pull_request':
      break
    default:
      throw new Error('Unexpected release event')
  }
  const { rust, ...pins } = Mise.parse(parse(readFileSync('mise.toml', 'utf8'))).tools
  const tools = { ...pins, rust: rust.version }
  const registry = z
    .object({ package: z.object({ 'rust-version': z.string() }) })
    .parse(parse(readFileSync('crates/stopdividingbyfour-registry/Cargo.toml', 'utf8')))
  const minimum = {
    rust: cargo.workspace.package['rust-version'],
    registry: registry.package['rust-version'],
    node: node.engines.node.slice(2),
    python: python.project['requires-python'].slice(2),
  }
  const include = builders.map(({ target, runner }) => ({
    target,
    runner,
    native: nativeName(target),
    task: target === mainBuilder ? 'pack' : 'pack-native',
  }))
  return { version, tools, minimum, matrix: { include }, sizePlatform }
}

if (import.meta.main) {
  const { version, tools, minimum, matrix, sizePlatform } = plan(process.env, () =>
    execFileSync('git', ['merge-base', '--is-ancestor', 'HEAD', 'origin/main']),
  )
  const lines = [
    `version=${version}`,
    `package_name=${packageName}`,
    `tools=${JSON.stringify(tools)}`,
    `minimum=${JSON.stringify(minimum)}`,
    `matrix=${JSON.stringify(matrix)}`,
    `size_platform=${JSON.stringify(sizePlatform)}`,
  ]
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, lines.join('\n') + '\n')
  else console.log(lines.join('\n'))
}
