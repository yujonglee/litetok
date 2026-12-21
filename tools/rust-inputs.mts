import { createHash } from 'node:crypto'
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'

function hashPath(hash: ReturnType<typeof createHash>, targetPath: string): void {
  if (!existsSync(targetPath)) {
    hash.update(`missing:${targetPath}\0`)
    return
  }
  const stat = statSync(targetPath)
  if (stat.isDirectory()) {
    for (const entry of readdirSync(targetPath).sort()) {
      hashPath(hash, join(targetPath, entry))
    }
    return
  }
  hash.update(targetPath).update('\0').update(readFileSync(targetPath)).update('\0')
}

const hash = createHash('sha256')
const flags = Object.entries(process.env)
  .filter(([name]) =>
    /^(CARGO_(BUILD|TARGET|PROFILE|ENCODED_RUSTFLAGS)|RUSTFLAGS|RUSTDOCFLAGS|RUST_TEST_|PYO3_|CC$|CFLAGS$|CXX$|CXXFLAGS$|UPDATE_HEADER$|STOPDIVIDINGBYFOUR_CORPUS_SHA256$)/.test(
      name,
    ),
  )
  .sort(([a], [b]) => a.localeCompare(b))
hash.update(JSON.stringify(flags)).update('\0')

for (const envName of ['STOPDIVIDINGBYFOUR_REGISTRY_DIR', 'STOPDIVIDINGBYFOUR_CORPUS'] as const) {
  const dir = process.env[envName]
  if (dir) {
    hash.update(`${envName}=`)
    hashPath(hash, dir)
  }
}

console.log(hash.digest('hex'))
