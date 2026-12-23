import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { normalize } from 'node:path'
import { test } from 'node:test'
import { rolldown } from 'rolldown'

test('a TextTokenizer-only bundle includes the core module and omits registry bytes', async (t) => {
  // Resolve the package's public export from an entry in this directory.
  const input = import.meta.filename
  const bundle = await rolldown({
    input,
    plugins: [
      {
        name: 'text-only',
        load(id) {
          if (normalize(id) === input) return "export { TextTokenizer } from 'stopdividingbyfour'"
        },
      },
    ],
  })
  t.after(() => bundle.close())
  const { output } = await bundle.generate({})
  const code = output.map((chunk) => chunk.code).join('')
  const bytes = (file) => readFileSync(new URL(file, import.meta.url), 'base64')
  assert.ok(code.includes(bytes('./stopdividingbyfour.wasm')))
  assert.ok(!code.includes(bytes('./registry.wasm')))
})
