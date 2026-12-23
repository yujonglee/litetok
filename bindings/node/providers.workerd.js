import registry from './registry.wasm'
import { createProviders } from './wasm-registry.js'

export const { Estimator, Registry, estimateChatCompletions, estimateMessages, estimateResponses } = createProviders(
  () => registry,
)
