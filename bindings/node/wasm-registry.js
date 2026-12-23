import { string } from './glue.js'
import { registryClass, estimatorClass } from './registry.js'
import { invalid } from './requests.js'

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
      write(0, first)
      write(1, operation >= 2 ? '' : second)
      const length = sdk.run(operation)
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
