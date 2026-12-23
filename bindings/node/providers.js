import { registryBytes } from './registry-bytes.js'
import { createProviders } from './wasm-registry.js'

export const { Estimator, Registry, estimateChatCompletions, estimateMessages, estimateResponses } = createProviders(
  () => new WebAssembly.Module(Uint8Array.from(atob(registryBytes()), (c) => c.charCodeAt(0))),
)
