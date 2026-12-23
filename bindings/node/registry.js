// The model data `apps/registry` serves. The URL, environment variables, timeout and byte limit
// mirror `crates/stopdividingbyfour-providers/src/registry.rs`.

import { invalid, isObject, toJson } from './requests.js'

const REGISTRY_URL = 'https://registry.stopdividingbyfour.com/v1'

// Browsers have no `process`.
const variable = (name) => globalThis.process?.env?.[`STOPDIVIDINGBYFOUR_${name}`]

const fetchInTime = (url) => fetch(url, { signal: AbortSignal.timeout(3000) })

const maxBytes = 4 * 1024 * 1024

async function readSnapshot(response) {
  // Custom clients may provide just text(). Bound the stream for real fetch
  // responses, including when the server uses chunked transfer or compression.
  if (!response.body?.getReader) return response.text()
  const reader = response.body.getReader()
  const decoder = new TextDecoder('utf-8', { fatal: true })
  let size = 0
  let text = ''
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return text + decoder.decode()
      size += value.byteLength
      if (size > maxBytes) throw invalid('invalid registry: snapshot too large')
      text += decoder.decode(value, { stream: true })
    }
  } catch (error) {
    await reader.cancel()
    throw error
  }
}

const registries = new WeakSet()

export function registryClass(validate) {
  return class Registry {
    #json
    #version

    constructor(json) {
      if (json.length > maxBytes) throw invalid('invalid registry: snapshot too large')
      this.#version = validate(json)
      registries.add(this)
      this.#json = json
    }

    static fromJson(json) {
      if (typeof json !== 'string') throw invalid('invalid registry: expected a string')
      return new this(json)
    }

    static async fetch(options = {}) {
      const { url, fetch: get } = checked(options)
      const base = (url ?? (variable('REGISTRY_URL') || REGISTRY_URL)).replace(/\/+$/, '')
      try {
        if (!['', '0', undefined].includes(variable('OFFLINE'))) throw new Error('STOPDIVIDINGBYFOUR_OFFLINE is set')
        const target = `${base}/latest.json`
        const response = await (get ?? fetchInTime)(target)
        if (!response.ok) throw new Error(`${target} answered with status ${response.status}`)
        return this.fromJson(await readSnapshot(response))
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
}

function checked(options) {
  if (!isObject(options)) throw invalid('options must be an object')
  for (const key of Object.keys(options)) {
    if (!['url', 'fetch'].includes(key)) throw invalid(`options.${key} is not a known field`)
  }
  const { url, fetch } = options
  if (url !== undefined && typeof url !== 'string') throw invalid('url must be a string')
  if (fetch !== undefined && typeof fetch !== 'function') throw invalid('fetch must be a function')
  return options
}

/** Checks the `options` of `new Estimator(options)`, and returns the `models` as JSON. */
function modelsJson(options = {}) {
  if (!isObject(options)) throw invalid('invalid custom models: options must be an object')
  for (const key of Object.keys(options)) {
    if (key !== 'models' && key !== 'registry')
      throw invalid(`invalid custom models: options.${key} is not a known field`)
  }
  if (options.registry !== undefined && !registries.has(options.registry)) {
    throw invalid('registry must be a Registry')
  }
  return options.models === undefined ? '[]' : toJson(options.models)
}

export function estimatorClass(Registry, open) {
  return class Estimator {
    #session
    #fetchError

    constructor(options, fetchError = null) {
      this.#session = open(modelsJson(options), options?.registry?.json)
      this.#fetchError = fetchError
    }

    static async fetch(options = {}) {
      if (!isObject(options)) throw invalid('options must be an object')
      const { models, ...request } = options
      checked(request)
      let registry
      let reason
      try {
        registry = await Registry.fetch(request)
      } catch (error) {
        reason = error.message
      }
      return new Estimator({ models, registry }, reason)
    }

    get registryVersion() {
      return this.#session.registryVersion
    }

    get registryError() {
      return this.#fetchError
    }

    countEstimate(model, text) {
      return this.#session.countEstimate(model, text)
    }

    estimateMessages(body) {
      return this.#session.estimateMessages(toJson(body))
    }

    estimateChatCompletions(body) {
      return this.#session.estimateChatCompletions(toJson(body))
    }

    estimateResponses(body) {
      return this.#session.estimateResponses(toJson(body))
    }
  }
}
