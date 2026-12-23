import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import * as native from 'stopdividingbyfour/node'
import ts from 'typescript'

const file =
  process.env.REQUEST_CASES ?? new URL('../../crates/stopdividingbyfour-providers/tests/requests.json', import.meta.url)
const methods = {
  messages: 'estimateMessages',
  chat_completions: 'estimateChatCompletions',
  responses: 'estimateResponses',
}

// Compile object literals so newly supported fields also face excess-property checks.
function calls(method, body, missing = false) {
  const argument = JSON.stringify(body)
  const expect = missing ? '// @ts-expect-error A required request field is missing.\n' : ''
  return [`${expect}api.${method}(${argument})`, `${expect}estimator.${method}(${argument})`]
}

test('provider declarations accept the shared requests and require the same fields as Rust', () => {
  const lines = ["import * as api from 'stopdividingbyfour'", 'const estimator = new api.Estimator()']
  const cases = JSON.parse(readFileSync(file, 'utf8')).filter(({ estimate }) => estimate)
  assert.ok(cases.length > 0)
  for (const { api, body } of cases) {
    const method = methods[api]
    lines.push(...calls(method, body))
    for (const key of Object.keys(body)) {
      const partial = { ...body }
      delete partial[key]
      try {
        native[method](partial)
        lines.push(...calls(method, partial))
      } catch (error) {
        // Only a missing field should make the literal fail to compile.
        assert.match(error.message, /^invalid request body: missing field /)
        lines.push(...calls(method, partial, true))
      }
    }
  }

  const path = fileURLToPath(new URL('provider-fixtures.ts', import.meta.url)).replaceAll('\\', '/')
  const options = { module: ts.ModuleKind.NodeNext, strict: true, types: [], noEmit: true }
  const host = ts.createCompilerHost(options)
  const read = host.readFile
  host.readFile = (name) => (name === path ? lines.join('\n') : read(name))
  const program = ts.createProgram([path], options, host)
  const diagnostics = ts.getPreEmitDiagnostics(program)
  assert.equal(diagnostics.length, 0, ts.formatDiagnosticsWithColorAndContext(diagnostics, host))
})
