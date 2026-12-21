import { execFileSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { npmRegistry, Version } from '../../tools/lib/catalog.mts'
import { verifiedTarballs } from '../../tools/lib/packages.mts'

const { positionals } = parseArgs({ allowPositionals: true })
const [directory] = positionals
if (process.env.CI || process.env.GITHUB_ACTIONS || process.env.NX_DRY_RUN || !directory || positionals.length !== 1) {
  throw new Error('Local use only: node .github/scripts/bootstrap-npm.mts <tarball-directory>')
}
const npm = (...args: string[]) => execFileSync('npm', args, { stdio: 'inherit' })
npm('stage', 'publish', '--help')
for (const { file } of verifiedTarballs(directory, Version.parse('0.0.1'))) {
  npm('stage', 'publish', file, '--ignore-scripts', '--access=public', '--registry=' + npmRegistry)
}
