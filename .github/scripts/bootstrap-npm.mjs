import { execFileSync } from 'node:child_process'
import { verifiedTarballs } from './packages.mjs'

if (process.env.CI || process.argv.length !== 3) {
  throw new Error('Local use only: node .github/scripts/bootstrap-npm.mjs <tarball-directory>')
}
const npm = (...args) => execFileSync('npm', args, { stdio: 'inherit' })
npm('stage', 'publish', '--help')
for (const { file } of verifiedTarballs(process.argv[2], '0.0.1')) {
  npm('stage', 'publish', file, '--ignore-scripts', '--access=public', '--registry=https://registry.npmjs.org/')
}
