// Downloads the model data `apps/registry` serves. `REGISTRY_URL` is also in `registry.rs` in
// `crates/stopdividingbyfour-providers`.

import { invalid, isObject } from './requests.js'

const REGISTRY_URL = 'https://registry.stopdividingbyfour.com/v1'

async function download(url, timeoutMs) {
  const signal = AbortSignal.timeout(timeoutMs)
  try {
    const response = await fetch(url, { signal })
    if (!response.ok) throw new Error(`${url} answered with status ${response.status}`)
    return { json: await response.text() }
  } catch (error) {
    return { error: String(error?.cause?.message ?? error?.message ?? error) }
  }
}

/** `Estimator.fetch(options)`, for either `Estimator` class. */
export async function fetchEstimator(Estimator, options = {}) {
  if (!isObject(options)) throw invalid('options must be an object')
  const { version, url = REGISTRY_URL, timeoutMs = 3000, ...rest } = options
  if (version !== undefined && !(Number.isInteger(version) && version > 0)) {
    throw invalid('version must be a positive integer')
  }
  const { json, error } = await download(`${url}/${version ?? 'latest'}.json`, timeoutMs)
  const estimator = new Estimator(rest, json, error)
  // Falling back would change the counts a pinned version is there to keep.
  if (version !== undefined && estimator.registryVersion !== version) {
    const reason = estimator.registryError ?? 'the file has another version'
    throw new Error(`cannot use registry version ${version}: ${reason}`)
  }
  return estimator
}
