// Writes the package's declarations, `index.d.ts`, from the ones napi-rs generates for the addon.
// Both package entries encode strings for Utf8Text and accept provider bodies as objects.
// Other Uint8Array parameters are binary data.

import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import ts from 'typescript'

const read = (path) => readFileSync(new URL(path, import.meta.url), 'utf8')
const blocks = read('native.d.ts').split('\n\n')
const source = execFileSync(
  'cargo',
  ['run', '--locked', '--quiet', '-p', 'stopdividingbyfour-node', '--example', 'request-types'],
  {
    cwd: new URL('.', import.meta.url),
    encoding: 'utf8',
  },
)
const providers = ts.createSourceFile('providers.d.ts', source, ts.ScriptTarget.Latest, true)
const definitions = new Map(providers.statements.map(({ name, type }) => [name.text, type]))

// Specta models serialized Rust values. Inputs can omit Option fields, use readonly
// arrays, and pass arbitrary JSON for fields that Rust stores as serde_json::Value.
function inputType(type) {
  if (ts.isTypeReferenceNode(type)) {
    const name = type.typeName.text
    const definition = definitions.get(name)
    if (!definition) throw new Error(`Missing Specta definition for ${name}`)
    // The provider ignores replay metadata when counting the text of tool calls.
    if (name === 'ChatMessage') return `{ ${definition.members.map(inputField).join('; ')}; tool_call_id?: string }`
    if (name === 'ResponseItem')
      return `(${inputType(definition)}) & { call_id?: string; id?: string; status?: string }`
    if (name === 'ToolCall') return `(${inputType(definition)}) & { id?: string }`
    return inputType(definition)
  }
  if (ts.isArrayTypeNode(type)) return `ReadonlyArray<${inputType(type.elementType)}>`
  if (ts.isUnionTypeNode(type)) return type.types.map(inputType).join(' | ')
  if (ts.isIntersectionTypeNode(type)) return type.types.map(inputType).join(' & ')
  if (ts.isParenthesizedTypeNode(type)) return `(${inputType(type.type)})`
  if (ts.isTypeLiteralNode(type)) return `{ ${type.members.map(inputField).join('; ')} }`
  if (type.kind === ts.SyntaxKind.AnyKeyword) return 'unknown'
  return type.getText()
}

function inputField({ name, type, questionToken }) {
  // The Responses deserializer treats a missing or null type as a message.
  if (name.text === 'type' && type.literal?.text === 'message') return 'type?: "message" | null'
  const optional =
    questionToken || (ts.isUnionTypeNode(type) && type.types.some((t) => t.literal?.kind === ts.SyntaxKind.NullKeyword))
  return `${name.getText()}${optional ? '?' : ''}: ${inputType(type)}`
}

function requestSignature(_, indent = '', name) {
  const fields = definitions.get(name).members.map(inputField)
  // This output limit is accepted by Anthropic but ignored when counting input.
  if (name === 'Messages') fields.push('max_tokens?: number')
  return `${indent}estimate${name}(body: {\n${fields.map((field) => indent + '  ' + field).join('\n')}\n${indent}})`
}

// `registry.js` and the two `Estimator` classes implement these.
const REQUEST = `/** Which registry to download, and how. */
export interface RegistryRequest {
  /**
   * The base URL, for a copy you serve yourself. When left out, the environment variable
   * \`STOPDIVIDINGBYFOUR_REGISTRY_URL\`, then \`https://registry.stopdividingbyfour.com/v1\`.
   */
  url?: string
  /** Used in place of the global \`fetch\` with a timeout of 3 seconds. */
  fetch?: (url: string) => Promise<{
    /** Whether the request succeeded. */
    ok: boolean
    /** The HTTP status code. */
    status: number
    /** Reads the body. */
    text(): Promise<string>
  }>
}`
const REGISTRY = `/** Model data newer than the data in this release, for an \`Estimator\`. */
export declare class Registry {
  private constructor()
  /** Reads a registry file, without using the network. */
  static fromJson(json: string): Registry
  /**
   * Downloads the latest registry.
   * A nonempty \`STOPDIVIDINGBYFOUR_OFFLINE\` value other than \`0\` blocks downloads.
   */
  static fetch(options?: RegistryRequest): Promise<Registry>
  /** The version of the data. It goes up with every change. */
  get version(): number
  /** The file it was read from, to save and pass to \`fromJson\` later. */
  get json(): string
}`
const ESTIMATOR = `  constructor(options?: { models?: ReadonlyArray<CustomModel>; registry?: Registry })
  /**
   * Downloads the latest registry, then adds the custom models. A failed download
   * leaves the built-in data in use and sets \`registryError\`.
   */
  static fetch(options?: RegistryRequest & { models?: ReadonlyArray<CustomModel> }): Promise<Estimator>
  /** Why \`fetch\` fell back to the built-in data, or \`null\`. */
  get registryError(): string | null
`
const aliases = [
  'export type Utf8Text = Uint8Array',
  'export type MessagesJson = string',
  'export type ResponsesJson = string',
]
for (const alias of aliases) {
  if (!blocks.some((block) => block.includes(alias))) throw new Error(`native.d.ts is missing ${alias}`)
}
const isAlias = (block) => aliases.some((alias) => block.includes(alias))
const declarations = blocks
  .filter((block) => !isAlias(block) && !block.includes('__napiBindingTarget') && !block.includes('auto-generated'))
  .join('\n\n')
  .replaceAll(/\bUtf8Text\b/g, 'string | Uint8Array')
  .replaceAll(/(^  )?estimate(\w+)\(json: (?:Messages|Responses)Json\)/gm, requestSignature)
  .trimEnd()
  .replace('  constructor(models: string, registry?: string)\n', ESTIMATOR)
if (!declarations.includes(ESTIMATOR)) throw new Error('native.d.ts does not declare Estimator')

writeFileSync(
  new URL('index.d.ts', import.meta.url),
  `// Generated by build-types.js from native.d.ts and Rust provider types.\n\n${declarations}\n\n${REGISTRY}\n\n${REQUEST}\n`,
)
