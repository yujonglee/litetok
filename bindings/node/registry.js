// The model data `apps/registry` serves. `REGISTRY_URL` and the variables are also in `registry.rs`
// in `crates/stopdividingbyfour-providers`.

import { invalid, isObject } from './requests.js'

const REGISTRY_URL = 'https://registry.stopdividingbyfour.com/v1'

// Browsers have no `process`.
const variable = (name) => globalThis.process?.env?.[`STOPDIVIDINGBYFOUR_${name}`]

const fetchInTime = (url) => fetch(url, { signal: AbortSignal.timeout(3000) })

export class Registry {
  #json
  #version

  constructor(json) {
    let file
    try {
      file = JSON.parse(json)
    } catch (error) {
      throw invalid(`invalid registry: ${error.message}`)
    }
    const { version, models } = isObject(file) ? file : {}
    if (!Number.isInteger(version) || version < 1 || version > 0xffff_ffff || !Array.isArray(models)) {
      throw invalid('invalid registry: expected a version and a list of models')
    }
    this.#json = json
    this.#version = version
  }

  static fromJson(json) {
    if (typeof json !== 'string') throw invalid('invalid registry: expected a string')
    return new Registry(json)
  }

  static async fetch(options = {}) {
    const { url, version, fetch: get } = checked(options)
    const base = (url ?? (variable('REGISTRY_URL') || REGISTRY_URL)).replace(/\/+$/, '')
    try {
      if (!['', '0', undefined].includes(variable('OFFLINE'))) throw new Error('STOPDIVIDINGBYFOUR_OFFLINE is set')
      const target = `${base}/${version ?? 'latest'}.json`
      const response = await (get ?? fetchInTime)(target)
      if (!response.ok) throw new Error(`${target} answered with status ${response.status}`)
      const registry = new Registry(await response.text())
      if (version !== undefined && registry.version !== version) {
        throw new Error(`expected version ${version}, not ${registry.version}`)
      }
      return registry
    } catch (error) {
      const reason = error?.cause?.message || error?.message || error
      throw new Error(`cannot fetch the registry: ${reason}`, { cause: error })
    }
  }

  get version() {
    return this.#version
  }

  get json() {
    return this.#json
  }
}

function checked(options) {
  if (!isObject(options)) throw invalid('options must be an object')
  for (const key of Object.keys(options)) {
    if (!['url', 'version', 'fetch'].includes(key)) throw invalid(`options.${key} is not a known field`)
  }
  const { url, version, fetch } = options
  if (url !== undefined && typeof url !== 'string') throw invalid('url must be a string')
  if (version !== undefined && !(Number.isInteger(version) && version > 0)) {
    throw invalid('version must be a positive integer')
  }
  if (fetch !== undefined && typeof fetch !== 'function') throw invalid('fetch must be a function')
  return options
}

/** `Estimator.fetch(options)`, for either `Estimator` class. */
export async function fetchEstimator(Estimator, options = {}) {
  if (!isObject(options)) throw invalid('options must be an object')
  const { models, ...request } = options
  checked(request)
  let registry
  let reason
  try {
    registry = await Registry.fetch(request)
  } catch (error) {
    // Falling back would change the counts a pinned version is there to keep.
    if (request.version !== undefined) throw error
    reason = error.message
  }
  return new Estimator({ models, registry }, reason)
}
