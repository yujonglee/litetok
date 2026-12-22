// Custom models. `parseModels` mirrors `definition.rs` in `crates/stopdividingbyfour-providers`, which the
// native addon uses. Both must pass that crate's `tests/custom-models.json`.

import { isRegistry } from './registry.js'
import { invalid, isObject, toJson } from './requests.js'

/** Checks the `options` of `new Estimator(options)`, and returns the `models` as JSON. */
export function modelsJson(options = {}) {
  if (!isObject(options)) throw invalid('invalid custom models: options must be an object')
  for (const key of Object.keys(options)) {
    if (key !== 'models' && key !== 'registry')
      throw invalid(`invalid custom models: options.${key} is not a known field`)
  }
  if (options.registry !== undefined && !isRegistry(options.registry)) {
    throw invalid('registry must be a Registry')
  }
  return options.models === undefined ? '[]' : toJson(options.models)
}

// In the order the module lays them out: `Framing`, then its `ToolFraming`.
const FRAMING = ['perMessage', 'perName', 'reply', 'system']
const TOOLS = [
  'present',
  'presentSerial',
  'choiceAny',
  'choiceTool',
  'singleCall',
  'parallelTurn',
  'parallelCall',
  'perInput',
]
const MAX_FRAMING = 65_535
// `ModelId::new`: no whitespace or control characters.
const MODEL_ID = /^[^\0-\x20\x7f-\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+$/

function mustBe(path, expected) {
  return invalid(`invalid custom models: ${path} must be ${expected}`)
}

function entries(value, path) {
  if (!isObject(value)) throw mustBe(path, 'an object')
  return Object.entries(value)
}

function unknown(path, field) {
  return invalid(`invalid custom models: ${path}.${field} is not a known field`)
}

/**
 * Custom models by ID: the index of the base, and `[field, value]` for each framing value given,
 * where `field` counts through `FRAMING` and `TOOLS`.
 */
export function parseModels(json, modelIndex, debug) {
  const given = JSON.parse(json)
  if (!Array.isArray(given)) throw mustBe('models', 'an array')
  const ids = []
  const models = given.map((model, i) => {
    const path = `models[${i}]`
    for (const [field] of entries(model, path)) {
      if (!['id', 'base', 'framing'].includes(field)) throw unknown(path, field)
    }
    const { id, base = id, framing = {} } = model
    if (typeof id !== 'string') throw mustBe(`${path}.id`, 'a string')
    if (typeof base !== 'string') throw mustBe(`${path}.base`, 'a string')
    if (!MODEL_ID.test(id)) throw invalid(`invalid custom model ID ${debug(id)}`)
    const index = modelIndex.get(base)
    if (index === undefined) {
      if (model.base === undefined) {
        throw invalid(
          `invalid custom models: ${path}.base is required, because ${path}.id is not one of the request models`,
        )
      }
      throw invalid(`${debug(base)} is not a built-in model that custom model ${debug(id)} can use as its base`)
    }
    const values = []
    const read = (object, at, fields, offset) => {
      for (const [field, value] of entries(object, at)) {
        if (offset === 0 && field === 'tools') {
          read(value, `${at}.tools`, TOOLS, FRAMING.length)
          continue
        }
        const slot = fields.indexOf(field)
        if (slot < 0) throw unknown(at, field)
        if (!Number.isInteger(value) || value < 0 || value > MAX_FRAMING) {
          throw mustBe(`${at}.${field}`, `an integer from 0 to ${MAX_FRAMING}`)
        }
        values.push([offset + slot, value])
      }
    }
    read(framing, `${path}.framing`, FRAMING, 0)
    ids.push(id)
    return [id, { index, values }]
  })
  const twice = ids.find((id, i) => ids.indexOf(id) < i)
  if (twice !== undefined) throw invalid(`custom model ${debug(twice)} is defined twice`)
  return new Map(models)
}
