import core from './core.workerd.js'
import registry from './registry.wasm'
import { createProviders } from './wasm-registry.js'

export const { Estimator, Registry } = createProviders(core.openOffline, () => registry)
