import { execFileSync } from 'node:child_process'
import { Version } from './catalog.mts'
import { verifiedTarballs } from './packages.mts'

const directory = process.argv[2]
if (process.env.CI || process.env.GITHUB_ACTIONS || process.env.NX_DRY_RUN || !directory || process.argv.length !== 3) {
  throw new Error('Local use only: node .github/scripts/bootstrap-npm.mts <tarball-directory>')
}
const npm = (...args: string[]) => execFileSync('npm', args, { stdio: 'inherit' })
npm('stage', 'publish', '--help')
for (const { file } of verifiedTarballs(directory, Version.parse('0.0.1'))) {
  npm('stage', 'publish', file, '--ignore-scripts', '--access=public', '--registry=https://registry.npmjs.org/')
}
