import { execFileSync } from 'node:child_process'
import { parseArgs } from 'node:util'
import { npmRegistry, Version } from '../../tools/lib/catalog.mts'
import { manifests } from '../../tools/lib/manifests.mts'
import { verifiedTarballs } from '../../tools/lib/packages.mts'

const { positionals } = parseArgs({ allowPositionals: true })
const [directory, version] = positionals
if (process.env.CI || process.env.GITHUB_ACTIONS || process.env.NX_DRY_RUN || !directory || positionals.length > 2) {
  throw new Error('Local use only: node .github/scripts/bootstrap-npm.mts <tarball-directory> [version]')
}
const packages = verifiedTarballs(directory, version === undefined ? manifests().version : Version.parse(version))
const npm = (...args: string[]) => execFileSync('npm', args, { stdio: 'inherit' })
npm('stage', 'publish', '--help')
for (const { file } of packages) {
  npm('stage', 'publish', file, '--ignore-scripts', '--access=public', '--registry=' + npmRegistry)
}
