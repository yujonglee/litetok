import { string } from './glue.js'
import { registryClass, estimatorClass } from './registry.js'
import { invalid } from './requests.js'
import { ENCODE_INTO_MAX } from './utf8.js'

export function createProviders(loadRegistry) {
  // Keep the allocator and serde separate from the no_std counting ABI. Compile
  // once on first use, and let GC reclaim the entire generation with its owner.
  let registryModule
  function bind(models, json) {
    registryModule ??= loadRegistry()
    const sdk = new WebAssembly.Instance(registryModule).exports
    const encoder = new TextEncoder()
    const decoder = new TextDecoder()
    function write(index, value) {
      const bytes = value instanceof Uint8Array ? value : encoder.encode(string(value))
      if (bytes.length > 0x7fffffff) throw invalid('input too long')
      const ptr = sdk.input(index, bytes.length)
      new Uint8Array(sdk.memory.buffer, ptr, bytes.length).set(bytes)
    }
    function run(operation, first, second) {
      // For ordinary request bodies, encode directly into the session's input
      // buffer and shrink it to the actual UTF-8 byte count before parsing.
      if (operation >= 3 && first.length * 3 <= ENCODE_INTO_MAX) {
        const capacity = first.length * 3
        const ptr = sdk.input(0, capacity)
        const buffer = new Uint8Array(sdk.memory.buffer, ptr, capacity)
        sdk.input(0, encoder.encodeInto(first, buffer).written)
      } else {
        write(0, first)
      }
      if (operation < 2) write(1, second)
      const length = sdk.run(operation)
      if (length === 0) {
        const counts = new DataView(sdk.memory.buffer, sdk.counts(), 24)
        return {
          total: counts.getInt32(0, true),
          text: counts.getInt32(4, true),
          image: counts.getInt32(8, true),
          audio: counts.getInt32(12, true),
          overhead: counts.getInt32(16, true),
          calibrated: Boolean(counts.getInt32(20, true)),
        }
      }
      const result = JSON.parse(decoder.decode(new Uint8Array(sdk.memory.buffer, sdk.output(), length)))
      if (result?.error) throw invalid(result.error)
      return result
    }
    return {
      registryVersion: json === undefined ? run(2, models) : run(0, json, models),
      countEstimate: (model, text) => run(1, string(model), text),
      estimateMessages: (body) => run(3, body),
      estimateChatCompletions: (body) => run(4, body),
      estimateResponses: (body) => run(5, body),
    }
  }

  const Registry = registryClass((json) => bind('[]', json).registryVersion)
  const Estimator = estimatorClass(Registry, bind)
  let offline
  const defaults = () => (offline ??= new Estimator())
  return {
    Estimator,
    Registry,
    estimateMessages: (body) => defaults().estimateMessages(body),
    estimateChatCompletions: (body) => defaults().estimateChatCompletions(body),
    estimateResponses: (body) => defaults().estimateResponses(body),
  }
}
