import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { appendFileSync, readFileSync } from 'node:fs'
import { parse } from 'smol-toml'
import { manifests, table } from '../../tools/manifests.mts'
import { checkReleaseTag, mainBuilder, platforms, stable } from './catalog.mts'

export function plan(env: NodeJS.ProcessEnv, onMain: () => void) {
  const { version } = manifests()
  switch (env.GITHUB_EVENT_NAME) {
    case 'push':
      checkReleaseTag(version, env)
      onMain()
      break
    case 'workflow_dispatch':
      assert(env.GITHUB_REF === 'refs/heads/main' && env.CONFIRM === version,
        'Confirm the current version on main for PyPI only')
      break
    case 'pull_request':
      break
    default:
      throw new Error('Unexpected release event')
  }
  const pins = table(parse(readFileSync('mise.toml', 'utf8')).tools)
  const tools = {
    node: pins.node, npm: pins.npm, pnpm: pins.pnpm, rust: table(pins.rust).version, python: pins.python, maturin: pins.maturin,
  }
  for (const pin of Object.values(tools)) stable(pin)
  const include = platforms.map(({ target, runner }) => ({
    target, runner, task: target === mainBuilder ? 'pack' : 'pack-native',
  }))
  return { version, tools, matrix: { include } }
}

if (import.meta.main) {
  const { version, tools, matrix } = plan(process.env, () =>
    execFileSync('git', ['merge-base', '--is-ancestor', 'HEAD', 'origin/main']))
  const lines = [`version=${version}`, `tools=${JSON.stringify(tools)}`, `matrix=${JSON.stringify(matrix)}`]
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, lines.join('\n') + '\n')
  else console.log(lines.join('\n'))
}
