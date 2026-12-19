import { createHash, randomUUID } from 'node:crypto'

const external = process.env.LITETOK_REGISTRY_DIR || process.env.LITETOK_CORPUS
const flags = Object.entries(process.env).filter(([name]) =>
  /^(CARGO_(BUILD|TARGET|PROFILE|ENCODED_RUSTFLAGS)|RUSTFLAGS|RUSTDOCFLAGS|RUST_TEST_|PYO3_|CC$|CFLAGS$)/.test(name),
)
console.log(external ? randomUUID() : createHash('sha256').update(JSON.stringify(flags.sort())).digest('hex'))
